use keepass::{
    config::{DatabaseConfig, DatabaseVersion, KdfConfig},
    db::DatabaseOpenError,
    Database, DatabaseKey,
};
use secrecy::ExposeSecret;

use crate::model::{Credentials, VaultError};

pub(crate) const LOGINS: &str = "Logins";
pub(crate) const COMMANDS: &str = "Comandos";
const MIN_MASTER_CHARS: usize = 12;

pub struct Vault {
    pub(crate) db: Database,
}

fn database_key(creds: &Credentials) -> Result<DatabaseKey, VaultError> {
    let mut key = DatabaseKey::new();
    let password = creds.password.expose_secret();
    // KeePass admite bóvedas con solo archivo clave: una contraseña vacía es "sin contraseña".
    if !password.is_empty() {
        key = key.with_password(password);
    }
    if let Some(file) = &creds.key_file {
        key = key
            .with_keyfile(&mut file.expose_secret())
            .map_err(|_| VaultError::BadCredentials)?;
    }
    if key.is_empty() {
        return Err(VaultError::BadCredentials);
    }
    Ok(key)
}

fn kdbx4_config() -> DatabaseConfig {
    let mut config = DatabaseConfig::default();
    config.kdf_config = KdfConfig::Argon2id {
        iterations: 10,
        memory: 64 * 1024 * 1024,
        parallelism: 4,
        version: argon2::Version::Version13,
    };
    config
}

fn open_error(e: DatabaseOpenError) -> VaultError {
    match e {
        DatabaseOpenError::Key(_) => VaultError::BadCredentials,
        DatabaseOpenError::UnsupportedVersion => VaultError::Unsupported,
        _ => VaultError::Corrupt,
    }
}

impl Vault {
    pub fn create(creds: &Credentials) -> Result<Vault, VaultError> {
        if creds.password.expose_secret().chars().count() < MIN_MASTER_CHARS {
            return Err(VaultError::WeakPassword);
        }
        let mut db = Database::with_config(kdbx4_config());
        db.meta.database_name = Some("local-vault".into());
        db.meta.recyclebin_enabled = Some(false);
        let mut root = db.root_mut();
        root.name = "local-vault".into();
        root.add_group().name = LOGINS.into();
        root.add_group().name = COMMANDS.into();
        Ok(Vault { db })
    }

    pub fn from_bytes(bytes: &[u8], creds: &Credentials) -> Result<Vault, VaultError> {
        let mut db = Database::parse(bytes, database_key(creds)?).map_err(open_error)?;
        match db.config.version {
            DatabaseVersion::KDB4(_) => db.upgrade().map_err(|_| VaultError::Unsupported)?,
            _ => return Err(VaultError::Unsupported),
        }
        Ok(Vault { db })
    }

    pub fn to_bytes(&self, creds: &Credentials) -> Result<Vec<u8>, VaultError> {
        let mut out = Vec::new();
        self.db
            .save(&mut out, database_key(creds)?)
            .map_err(|e| VaultError::Io(format!("No se pudo cifrar la bóveda: {e}")))?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use keepass::{config::{DatabaseVersion, KdfConfig}, DatabaseKey};
    use std::io::Write;

    const PASSWORD: &str = "correcta-caballo-ñ";

    fn creds(password: &str) -> Credentials {
        Credentials::new(password.into(), None).unwrap()
    }

    fn creds_with_key(password: &str, key: &[u8]) -> Credentials {
        let mut file = tempfile::NamedTempFile::new().unwrap();
        file.write_all(key).unwrap();
        Credentials::new(password.into(), Some(file.path())).unwrap()
    }

    #[test]
    fn roundtrip_password() {
        let c = creds(PASSWORD);
        let bytes = Vault::create(&c).unwrap().to_bytes(&c).unwrap();
        let vault = Vault::from_bytes(&bytes, &c).unwrap();
        let names: Vec<_> = vault.db.root().groups().map(|g| g.name.clone()).collect();
        assert_eq!(names, ["Logins", "Comandos"]);
    }

    #[test]
    fn roundtrip_key_file() {
        let c = creds_with_key(PASSWORD, b"contenido del archivo clave");
        let bytes = Vault::create(&c).unwrap().to_bytes(&c).unwrap();
        assert!(Vault::from_bytes(&bytes, &c).is_ok());
    }

    #[test]
    fn wrong_password_is_bad_credentials() {
        let c = creds(PASSWORD);
        let bytes = Vault::create(&c).unwrap().to_bytes(&c).unwrap();
        let err = Vault::from_bytes(&bytes, &creds("otra contraseña")).err();
        assert_eq!(err, Some(VaultError::BadCredentials));
    }

    #[test]
    fn missing_key_file_is_bad_credentials() {
        let c = creds_with_key(PASSWORD, b"clave");
        let bytes = Vault::create(&c).unwrap().to_bytes(&c).unwrap();
        let err = Vault::from_bytes(&bytes, &creds(PASSWORD)).err();
        assert_eq!(err, Some(VaultError::BadCredentials));
    }

    #[test]
    fn truncated_file_is_corrupt() {
        let c = creds(PASSWORD);
        let bytes = Vault::create(&c).unwrap().to_bytes(&c).unwrap();
        for len in [0, 5, 12, 100, bytes.len() / 2, bytes.len() - 1] {
            let err = Vault::from_bytes(&bytes[..len], &c).err();
            assert_eq!(err, Some(VaultError::Corrupt), "longitud {len}");
        }
    }

    #[test]
    fn eleven_chars_is_weak_password() {
        // 11 caracteres, pero más de 12 bytes.
        assert_eq!(Vault::create(&creds("ñññññññññññ")).err(), Some(VaultError::WeakPassword));
        assert!(Vault::create(&creds("ññññññññññññ")).is_ok());
    }

    #[test]
    fn uses_kdbx4_argon2id() {
        let c = creds(PASSWORD);
        let bytes = Vault::create(&c).unwrap().to_bytes(&c).unwrap();
        let db = Database::parse(&bytes, DatabaseKey::new().with_password(PASSWORD)).unwrap();
        assert!(matches!(db.config.version, DatabaseVersion::KDB4(_)));
        match db.config.kdf_config {
            KdfConfig::Argon2id { iterations, memory, parallelism, .. } => {
                assert_eq!((iterations, memory, parallelism), (10, 64 * 1024 * 1024, 4));
            }
            other => panic!("KDF inesperada: {other:?}"),
        }
    }
}
