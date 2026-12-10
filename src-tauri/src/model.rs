use std::path::Path;

use secrecy::{SecretSlice, SecretString};
use serde::Serialize;

/// Errores que llegan a la interfaz. Ningún mensaje incluye secretos.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize)]
#[serde(tag = "code", content = "message")]
pub enum VaultError {
    #[error("Contraseña o archivo clave incorrectos")]
    BadCredentials,
    #[error("La contraseña maestra necesita al menos 12 caracteres")]
    WeakPassword,
    #[error("El archivo está dañado o no es una bóveda")]
    Corrupt,
    #[error("Solo se admiten bóvedas KDBX 4")]
    Unsupported,
    #[error("La bóveda ha cambiado en el disco")]
    Conflict,
    #[error("La bóveda está bloqueada")]
    Locked,
    #[error("La entrada ya no existe")]
    NotFound,
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    Io(String),
}

impl From<std::io::Error> for VaultError {
    fn from(e: std::io::Error) -> Self {
        VaultError::Io(e.to_string())
    }
}

/// Contraseña maestra y contenido del archivo clave. El archivo se lee una sola vez,
/// para poder guardar aunque se retire el USB que lo contiene.
pub struct Credentials {
    pub(crate) password: SecretString,
    pub(crate) key_file: Option<SecretSlice<u8>>,
}

impl Credentials {
    pub fn new(password: SecretString, key_file: Option<&Path>) -> Result<Self, VaultError> {
        let key_file = key_file
            .map(|p| std::fs::read(p).map(SecretSlice::from))
            .transpose()
            .map_err(|e| VaultError::Io(format!("No se pudo leer el archivo clave: {e}")))?;
        Ok(Self { password, key_file })
    }
}
