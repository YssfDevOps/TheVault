//! La bóveda en disco: guardado atómico, detección de cambios externos y exportación.
use std::{
    fs::File,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

use sha2::{Digest, Sha256};

use crate::{
    model::{Credentials, VaultError},
    vault::Vault,
};

pub struct VaultFile {
    path: PathBuf,
    creds: Credentials,
    disk_hash: [u8; 32],
    pub vault: Vault,
}

fn hash(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    path.with_file_name(name)
}

fn io_error(what: &str, e: std::io::Error) -> VaultError {
    VaultError::Io(format!("{what}: {e}"))
}

/// Escribe `bytes` (ya cifrados) en `<dest>.tmp`, lo sincroniza y lo coloca en `dest`.
/// Si falla en cualquier punto, `dest` queda como estaba.
/// Escribe en un temporal, lo vuelca al disco y lo pone en su sitio de una vez.
pub(crate) fn write_atomically(dest: &Path, bytes: &[u8], backup: bool) -> Result<(), VaultError> {
    let tmp = with_suffix(dest, ".tmp");
    let result = (|| {
        let mut file = File::create(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        if backup && dest.exists() {
            std::fs::copy(dest, with_suffix(dest, ".bak"))?;
        }
        // En NTFS, renombrar sobre un archivo existente lo sustituye de una vez.
        std::fs::rename(&tmp, dest)
    })();
    if result.is_err() && tmp.is_file() {
        let _ = std::fs::remove_file(&tmp);
    }
    result.map_err(|e| io_error("No se pudo guardar el archivo", e))
}

impl VaultFile {
    pub fn create(path: &Path, creds: Credentials) -> Result<VaultFile, VaultError> {
        if path.exists() {
            return Err(VaultError::Invalid("Ya existe un archivo con ese nombre".into()));
        }
        let vault = Vault::create(&creds)?;
        let bytes = vault.to_bytes(&creds)?;
        write_atomically(path, &bytes, false)?;
        Ok(VaultFile { path: path.to_path_buf(), creds, disk_hash: hash(&bytes), vault })
    }

    pub fn open(path: &Path, creds: Credentials) -> Result<VaultFile, VaultError> {
        let bytes = std::fs::read(path).map_err(|e| io_error("No se pudo leer la bóveda", e))?;
        let vault = Vault::from_bytes(&bytes, &creds)?;
        Ok(VaultFile { path: path.to_path_buf(), creds, disk_hash: hash(&bytes), vault })
    }

    /// Guarda solo si nadie ha cambiado el archivo desde la última lectura o escritura.
    pub fn save(&mut self) -> Result<(), VaultError> {
        match std::fs::read(&self.path) {
            Ok(current) if hash(&current) == self.disk_hash => {}
            Ok(_) => return Err(VaultError::Conflict),
            Err(e) if e.kind() == ErrorKind::NotFound => return Err(VaultError::Conflict),
            Err(e) => return Err(io_error("No se pudo leer la bóveda", e)),
        }
        let bytes = self.vault.to_bytes(&self.creds)?;
        // La escritura de KDBX en `keepass` es experimental: comprobamos que se puede releer.
        Vault::from_bytes(&bytes, &self.creds)
            .map_err(|_| VaultError::Io("La copia cifrada no se pudo verificar; no se ha guardado".into()))?;
        write_atomically(&self.path, &bytes, true)?;
        self.disk_hash = hash(&bytes);
        Ok(())
    }

    /// Descarta lo que hay en memoria y vuelve a leer el archivo con las mismas credenciales.
    pub fn reload(&mut self) -> Result<(), VaultError> {
        let bytes = std::fs::read(&self.path).map_err(|e| io_error("No se pudo leer la bóveda", e))?;
        self.vault = Vault::from_bytes(&bytes, &self.creds)?;
        self.disk_hash = hash(&bytes);
        Ok(())
    }

    /// Copia cifrada del estado actual, abrible con las mismas credenciales.
    pub fn export_to(&self, dest: &Path) -> Result<(), VaultError> {
        let same = |a: &Path, b: &Path| match (a.canonicalize(), b.canonicalize()) {
            (Ok(a), Ok(b)) => a == b,
            _ => false,
        };
        if same(dest, &self.path) || with_suffix(&self.path, ".bak") == dest {
            return Err(VaultError::Invalid("Elige un archivo distinto de la bóveda abierta".into()));
        }
        write_atomically(dest, &self.vault.to_bytes(&self.creds)?, false)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// El archivo clave con el que se abrió, para exportarlo junto a la copia.
    pub fn key_file(&self) -> Option<&secrecy::SecretSlice<u8>> {
        self.creds.key_file.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{EntryInput, LoginInput};

    const PASSWORD: &str = "correcta-caballo-ñ";
    const SECRET: &str = "pimiento-morron-77";
    const USER: &str = "usuario-marcador@correo.es";

    fn creds() -> Credentials {
        Credentials::new(PASSWORD.into(), None).unwrap()
    }

    fn login() -> EntryInput {
        EntryInput::Login(LoginInput {
            site: "web.es".into(),
            username: USER.into(),
            password: SECRET.into(),
            url: String::new(),
            notes: String::new(),
        })
    }

    #[test]
    fn save_then_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v.kdbx");
        let mut vf = VaultFile::create(&path, creds()).unwrap();
        let id = vf.vault.add(login()).unwrap();
        vf.save().unwrap();
        vf.vault.add(login()).unwrap();
        vf.save().unwrap(); // un segundo guardado no da conflicto consigo mismo
        let back = VaultFile::open(&path, creds()).unwrap();
        assert_eq!(back.vault.get(id).unwrap(), login());
        assert_eq!(back.vault.search("").len(), 2);
        assert!(!dir.path().join("v.kdbx.tmp").exists());
        assert!(dir.path().join("v.kdbx.bak").exists());
    }

    #[test]
    fn open_with_wrong_password_fails() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v.kdbx");
        VaultFile::create(&path, creds()).unwrap();
        let bad = Credentials::new("no es esta contraseña".into(), None).unwrap();
        assert_eq!(VaultFile::open(&path, bad).err(), Some(VaultError::BadCredentials));
    }

    #[test]
    fn external_change_returns_conflict_and_keeps_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v.kdbx");
        let mut vf = VaultFile::create(&path, creds()).unwrap();

        // Otro programa (KeePassXC) guarda mientras tanto.
        let mut other = VaultFile::open(&path, creds()).unwrap();
        other.vault.add(login()).unwrap();
        other.save().unwrap();
        let external = std::fs::read(&path).unwrap();

        vf.vault.add(login()).unwrap();
        assert_eq!(vf.save().err(), Some(VaultError::Conflict));
        assert_eq!(std::fs::read(&path).unwrap(), external);

        // Recargar trae lo de fuera y permite guardar otra vez.
        vf.reload().unwrap();
        assert_eq!(vf.vault.search("").len(), 1);
        vf.vault.add(login()).unwrap();
        vf.save().unwrap();
    }

    #[test]
    fn deleted_file_is_conflict() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v.kdbx");
        let mut vf = VaultFile::create(&path, creds()).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(vf.save().err(), Some(VaultError::Conflict));
    }

    #[test]
    fn failed_write_keeps_previous_vault() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v.kdbx");
        let mut vf = VaultFile::create(&path, creds()).unwrap();
        let before = std::fs::read(&path).unwrap();
        // Un directorio donde iría el temporal hace fallar la escritura.
        std::fs::create_dir(dir.path().join("v.kdbx.tmp")).unwrap();
        vf.vault.add(login()).unwrap();
        assert!(matches!(vf.save(), Err(VaultError::Io(_))));
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert!(VaultFile::open(&path, creds()).is_ok());
        // Cuando el problema desaparece, el cambio pendiente se guarda.
        std::fs::remove_dir(dir.path().join("v.kdbx.tmp")).unwrap();
        vf.save().unwrap();
        assert_eq!(VaultFile::open(&path, creds()).unwrap().vault.search("").len(), 1);
    }

    #[test]
    fn create_refuses_existing_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v.kdbx");
        std::fs::write(&path, b"algo importante").unwrap();
        assert!(matches!(VaultFile::create(&path, creds()), Err(VaultError::Invalid(_))));
        assert_eq!(std::fs::read(&path).unwrap(), b"algo importante");
    }

    #[test]
    fn export_opens_with_same_credentials() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v.kdbx");
        let mut vf = VaultFile::create(&path, creds()).unwrap();
        let id = vf.vault.add(login()).unwrap();
        vf.save().unwrap();
        let dest = dir.path().join("copias").join("copia.kdbx");
        std::fs::create_dir(dir.path().join("copias")).unwrap();
        vf.export_to(&dest).unwrap();
        assert_eq!(VaultFile::open(&dest, creds()).unwrap().vault.get(id).unwrap(), login());
        assert!(matches!(vf.export_to(&path), Err(VaultError::Invalid(_))));
    }

    #[test]
    fn no_plaintext_marker_in_folder() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v.kdbx");
        let mut vf = VaultFile::create(&path, creds()).unwrap();
        vf.vault.add(login()).unwrap();
        vf.save().unwrap();
        vf.vault.add(login()).unwrap();
        vf.save().unwrap();
        vf.export_to(&dir.path().join("copia.kdbx")).unwrap();
        let mut files = 0;
        for f in std::fs::read_dir(dir.path()).unwrap() {
            let bytes = std::fs::read(f.unwrap().path()).unwrap();
            files += 1;
            for marker in [SECRET, USER, "web.es"] {
                assert!(!bytes.windows(marker.len()).any(|w| w == marker.as_bytes()), "{marker}");
            }
        }
        assert_eq!(files, 3); // bóveda, .bak y copia
    }
}
