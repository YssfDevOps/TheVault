use std::path::Path;

use chrono::NaiveDate;
use secrecy::{SecretSlice, SecretString};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zeroize::{Zeroize, ZeroizeOnDrop};

/// Errores que llegan a la interfaz. Ningún mensaje incluye secretos.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Serialize)]
#[serde(tag = "code", content = "message")]
pub enum VaultError {
    #[error("Ese archivo clave no abre esta bóveda")]
    BadCredentials,
    #[error("El archivo está dañado o no es una bóveda")]
    Corrupt,
    #[error("Solo se admiten bóvedas KDBX 4")]
    Unsupported,
    #[error("La bóveda ha cambiado fuera de la app")]
    Conflict,
    #[error("La bóveda no está abierta")]
    Locked,
    #[error("Todavía no hay ninguna bóveda")]
    NoVault,
    #[error("Este PC no tiene la clave de esa bóveda")]
    MissingKey,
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

    /// Solo archivo clave, sin contraseña: así abre la app la bóveda.
    pub fn from_key(key_file: SecretSlice<u8>) -> Self {
        Self { password: SecretString::from(String::new()), key_file: Some(key_file) }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Interpreter {
    #[default]
    PowerShell,
    Cmd,
    Bash,
}

impl Interpreter {
    pub fn as_str(self) -> &'static str {
        match self {
            Interpreter::PowerShell => "PowerShell",
            Interpreter::Cmd => "Cmd",
            Interpreter::Bash => "Bash",
        }
    }

    pub fn parse(s: &str) -> Interpreter {
        match s {
            "Cmd" => Interpreter::Cmd,
            "Bash" => Interpreter::Bash,
            _ => Interpreter::PowerShell,
        }
    }
}

/// Lo que la interfaz envía para crear o editar un login. Se borra de memoria al soltarse.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(rename_all = "camelCase")]
pub struct LoginInput {
    pub site: String,
    pub url: String,
    pub username: String,
    pub password: String,
    pub notes: String,
}

/// Códigos de respaldo de una cuenta (los que se dan al activar la verificación en dos pasos).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(rename_all = "camelCase")]
pub struct CodesInput {
    pub title: String,
    pub account: String,
    /// Un código por elemento, en el orden en que los dio el servicio.
    pub codes: Vec<String>,
    /// Códigos ya gastados. Al guardar se quedan solo los que siguen en `codes`.
    pub used: Vec<String>,
    pub notes: String,
}

/// Clave de una API: el secreto y, si lo hay, su identificador público.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyInput {
    pub title: String,
    /// ID de cliente, clave pública o usuario. Opcional.
    pub key_id: String,
    pub secret: String,
    pub url: String,
    #[zeroize(skip)]
    pub expires: Option<NaiveDate>,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(rename_all = "camelCase")]
pub struct CommandInput {
    pub title: String,
    pub command: String,
    #[zeroize(skip)]
    pub interpreter: Interpreter,
    pub tags: Vec<String>,
    pub description: String,
}

/// Texto libre protegido: el PIN de la tarjeta, la clave del wifi, una licencia...
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(rename_all = "camelCase")]
pub struct NoteInput {
    pub title: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum EntryInput {
    Login(LoginInput),
    Codes(CodesInput),
    ApiKey(ApiKeyInput),
    Command(CommandInput),
    Note(NoteInput),
}

impl EntryInput {
    pub fn kind(&self) -> EntryKind {
        match self {
            EntryInput::Login(_) => EntryKind::Login,
            EntryInput::Codes(_) => EntryKind::Codes,
            EntryInput::ApiKey(_) => EntryKind::ApiKey,
            EntryInput::Command(_) => EntryKind::Command,
            EntryInput::Note(_) => EntryKind::Note,
        }
    }

    pub fn title(&self) -> &str {
        match self {
            EntryInput::Login(l) => &l.site,
            EntryInput::Codes(c) => &c.title,
            EntryInput::ApiKey(a) => &a.title,
            EntryInput::Command(c) => &c.title,
            EntryInput::Note(n) => &n.title,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum EntryKind {
    Login,
    Codes,
    ApiKey,
    Command,
    Note,
}

impl EntryKind {
    pub const ALL: [EntryKind; 5] =
        [EntryKind::Login, EntryKind::Codes, EntryKind::ApiKey, EntryKind::Command, EntryKind::Note];
}

/// Lo que ve la lista: nunca incluye contraseñas, códigos, claves ni el texto de comandos o notas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntrySummary {
    pub id: Uuid,
    pub kind: EntryKind,
    pub title: String,
    pub subtitle: String,
    pub tags: Vec<String>,
    pub interpreter: Option<Interpreter>,
    pub favorite: bool,
    /// Códigos de respaldo: (sin usar, total).
    pub codes_left: Option<(usize, usize)>,
    /// Claves API: fecha de caducidad.
    pub expires: Option<NaiveDate>,
}
