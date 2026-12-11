//! La clave de la bóveda: un archivo clave de KeePass (formato XML 2.0) con 32 bytes aleatorios.
//! En este PC se guarda cifrado con DPAPI, ligado a la cuenta de Windows del usuario, para
//! abrir la bóveda sin pedir nada. Exportado tal cual, sirve para abrirla en KeePassXC.
use std::path::{Path, PathBuf};

use secrecy::{ExposeSecret, SecretSlice};
use sha2::{Digest, Sha256};
use windows::{
    core::w,
    Win32::{
        Foundation::{LocalFree, HLOCAL},
        Security::Cryptography::{
            CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
        },
    },
};
use zeroize::Zeroize;

use crate::model::VaultError;


/// Separa esta clave de cualquier otro dato que la misma cuenta proteja con DPAPI.
// No cambiar: las claves ya guardadas dependen de este valor.
const ENTROPY: &[u8] = b"local-vault/clave-boveda/v1";

/// Genera un archivo clave nuevo de KeePass (XML 2.0).
pub fn generate() -> Result<SecretSlice<u8>, VaultError> {
    let mut key = [0u8; 32];
    getrandom::fill(&mut key)
        .map_err(|_| VaultError::Io("El generador aleatorio del sistema no respondió".into()))?;
    let hash = hex::encode_upper(&Sha256::digest(key)[..4]);
    let mut hex = hex::encode_upper(key);
    key.zeroize();
    let mut xml = String::with_capacity(320);
    xml.push_str("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<KeyFile>\n\t<Meta>\n\t\t<Version>2.0</Version>\n\t</Meta>\n\t<Key>\n\t\t<Data Hash=\"");
    xml.push_str(&hash);
    xml.push_str("\">");
    for i in 0..8 {
        xml.push_str(if i % 4 == 0 { "\n\t\t\t" } else { " " });
        xml.push_str(&hex[i * 8..i * 8 + 8]);
    }
    xml.push_str("\n\t\t</Data>\n\t</Key>\n</KeyFile>\n");
    hex.zeroize();
    let out = SecretSlice::from(xml.as_bytes().to_vec());
    xml.zeroize();
    Ok(out)
}

fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 }
}

/// Copia la salida de DPAPI, la borra y libera su memoria.
unsafe fn take(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    let bytes = unsafe { std::slice::from_raw_parts_mut(out.pbData, out.cbData as usize) };
    let copy = bytes.to_vec();
    bytes.zeroize();
    let _ = unsafe { LocalFree(Some(HLOCAL(out.pbData.cast()))) };
    copy
}

/// Cifra con la cuenta de Windows del usuario actual.
pub fn protect(data: &[u8]) -> Result<Vec<u8>, VaultError> {
    let mut out = CRYPT_INTEGER_BLOB::default();
    let entropy = blob(ENTROPY);
    unsafe {
        CryptProtectData(&blob(data), w!("The Vault"), Some(&entropy), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)
            .map_err(|e| VaultError::Io(format!("Windows no pudo proteger la clave: {e}")))?;
        Ok(take(out))
    }
}

pub fn unprotect(data: &[u8]) -> Result<SecretSlice<u8>, VaultError> {
    let mut out = CRYPT_INTEGER_BLOB::default();
    let entropy = blob(ENTROPY);
    unsafe {
        CryptUnprotectData(&blob(data), None, Some(&entropy), None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out)
            .map_err(|_| VaultError::Io("La clave guardada no se puede usar con esta cuenta de Windows".into()))?;
        Ok(SecretSlice::from(take(out)))
    }
}

/// Dónde vive la clave protegida de una bóveda: una por bóveda, para que crear otra
/// nunca deje a la anterior sin su clave.
pub struct KeyStore {
    path: PathBuf,
}

impl KeyStore {
    pub fn for_vault(dir: &Path, vault: &Path) -> KeyStore {
        let id = vault.to_string_lossy().to_lowercase();
        let tag = hex::encode(&Sha256::digest(id.as_bytes())[..8]);
        KeyStore { path: dir.join(format!("clave-{tag}.dpapi")) }
    }

    pub fn delete(&self) -> Result<(), VaultError> {
        match std::fs::remove_file(&self.path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }
    pub fn save(&self, key: &SecretSlice<u8>) -> Result<(), VaultError> {
        let protected = protect(key.expose_secret())?;
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        crate::storage::write_atomically(&self.path, &protected, false)
    }

    /// Aparta la clave guardada (si hay) con otro nombre. Devuelve dónde quedó.
    pub fn set_aside(&self) -> Result<Option<PathBuf>, VaultError> {
        if !self.path.is_file() {
            return Ok(None);
        }
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let aside = self.path.with_extension(format!("{stamp}.anterior.dpapi"));
        std::fs::rename(&self.path, &aside)?;
        Ok(Some(aside))
    }

    pub fn restore(&self, aside: &Path) -> Result<(), VaultError> {
        std::fs::rename(aside, &self.path)?;
        Ok(())
    }

    /// `None` si todavía no hay clave guardada.
    pub fn load(&self) -> Result<Option<SecretSlice<u8>>, VaultError> {
        match std::fs::read(&self.path) {
            Ok(blob) => unprotect(&blob).map(Some),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{model::Credentials, vault::Vault};
    use secrecy::ExposeSecret;
    use sha2::{Digest, Sha256};

    fn between<'a>(s: &'a str, a: &str, b: &str) -> &'a str {
        let start = s.find(a).unwrap() + a.len();
        &s[start..start + s[start..].find(b).unwrap()]
    }

    #[test]
    fn generated_key_is_keepass_xml_v2() {
        let key = generate().unwrap();
        let text = std::str::from_utf8(key.expose_secret()).unwrap();
        assert!(text.starts_with("<?xml"));
        assert_eq!(between(text, "<Version>", "</Version>"), "2.0");
        let hex: String = between(text, "\">", "</Data>").split_whitespace().collect();
        assert_eq!(hex.len(), 64);
        let bytes = hex::decode(&hex).unwrap();
        let hash = hex::encode_upper(&Sha256::digest(&bytes)[..4]);
        assert_eq!(between(text, "Hash=\"", "\""), hash);
    }

    #[test]
    fn two_keys_differ() {
        assert_ne!(generate().unwrap().expose_secret(), generate().unwrap().expose_secret());
    }

    #[test]
    fn protect_roundtrip_hides_the_key() {
        let key = generate().unwrap();
        let blob = protect(key.expose_secret()).unwrap();
        let text = std::str::from_utf8(key.expose_secret()).unwrap();
        let first_group = between(text, "\">", "</Data>").split_whitespace().next().unwrap();
        assert!(!blob.windows(first_group.len()).any(|w| w == first_group.as_bytes()));
        assert_eq!(unprotect(&blob).unwrap().expose_secret(), key.expose_secret());
    }

    #[test]
    fn unprotect_garbage_is_error() {
        assert!(unprotect(b"esto no es un blob de DPAPI").is_err());
    }

    #[test]
    fn keystore_save_then_load() {
        let dir = tempfile::tempdir().unwrap();
        let store = KeyStore::for_vault(&dir.path().join("sub"), Path::new(r"C:\b\v.kdbx"));
        assert!(store.load().unwrap().is_none());
        let key = generate().unwrap();
        store.save(&key).unwrap();
        assert_eq!(store.load().unwrap().unwrap().expose_secret(), key.expose_secret());
        // Otra bóveda no ve esa clave; la misma ruta con otras mayúsculas, sí.
        assert!(KeyStore::for_vault(&dir.path().join("sub"), Path::new(r"C:\b\otra.kdbx")).load().unwrap().is_none());
        assert!(KeyStore::for_vault(&dir.path().join("sub"), Path::new(r"c:\B\V.kdbx")).load().unwrap().is_some());
        store.delete().unwrap();
        assert!(store.load().unwrap().is_none());
    }

    #[test]
    fn vault_opens_with_generated_key_only() {
        let c = Credentials::from_key(generate().unwrap());
        let bytes = Vault::create(&c).unwrap().to_bytes(&c).unwrap();
        assert!(Vault::from_bytes(&bytes, &c).is_ok());
        let other = Credentials::from_key(generate().unwrap());
        assert_eq!(Vault::from_bytes(&bytes, &other).err(), Some(VaultError::BadCredentials));
    }
}
