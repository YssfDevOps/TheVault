//! La bóveda abierta y el borrado diferido del portapapeles.
//! No toca el reloj ni el portapapeles: recibe `now` y devuelve lo que hay que hacer.
use std::time::Instant;

use crate::{model::VaultError, storage::VaultFile};

#[derive(Default)]
pub struct Session {
    file: Option<VaultFile>,
    /// Secuencia del portapapeles de la última contraseña copiada y cuándo borrarla.
    pending_clipboard: Option<(u32, Instant)>,
}

impl Session {
    pub fn open(&mut self, file: VaultFile) {
        self.file = Some(file);
    }

    /// Cierra la bóveda. Devuelve la secuencia de una contraseña aún en el portapapeles.
    pub fn close(&mut self) -> Option<u32> {
        // Al soltar la bóveda, los valores protegidos de `keepass` se borran de memoria.
        self.file = None;
        self.pending_clipboard.take().map(|(seq, _)| seq)
    }

    pub fn is_open(&self) -> bool {
        self.file.is_some()
    }

    pub fn file(&mut self) -> Result<&mut VaultFile, VaultError> {
        self.file.as_mut().ok_or(VaultError::Locked)
    }

    pub fn clipboard_copied(&mut self, sequence: u32, clear_at: Instant) {
        self.pending_clipboard = Some((sequence, clear_at));
    }

    /// Si ya toca borrar la contraseña copiada, la devuelve y la olvida.
    pub fn clipboard_due(&mut self, now: Instant) -> Option<u32> {
        match self.pending_clipboard {
            Some((seq, at)) if now >= at => {
                self.pending_clipboard = None;
                Some(seq)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{keyfile, model::Credentials};
    use std::time::Duration;

    fn file(dir: &tempfile::TempDir) -> VaultFile {
        let creds = Credentials::from_key(keyfile::generate().unwrap());
        VaultFile::create(&dir.path().join("v.kdbx"), creds).unwrap()
    }

    #[test]
    fn starts_closed() {
        let mut s = Session::default();
        assert!(!s.is_open());
        assert_eq!(s.file().err(), Some(VaultError::Locked));
    }

    #[test]
    fn closed_session_rejects_vault_access() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Session::default();
        s.open(file(&dir));
        assert!(s.file().is_ok());
        s.close();
        assert!(!s.is_open());
        assert_eq!(s.file().err(), Some(VaultError::Locked));
    }

    #[test]
    fn close_returns_pending_secret() {
        let mut s = Session::default();
        s.clipboard_copied(42, Instant::now() + Duration::from_secs(60));
        assert_eq!(s.close(), Some(42));
        assert_eq!(s.close(), None);
    }

    #[test]
    fn clipboard_due_after_deadline_only_once() {
        let t0 = Instant::now();
        let mut s = Session::default();
        s.clipboard_copied(7, t0 + Duration::from_secs(20));
        assert_eq!(s.clipboard_due(t0 + Duration::from_secs(19)), None);
        assert_eq!(s.clipboard_due(t0 + Duration::from_secs(20)), Some(7));
        assert_eq!(s.clipboard_due(t0 + Duration::from_secs(21)), None);
        // Una copia nueva sustituye a la anterior.
        s.clipboard_copied(8, t0 + Duration::from_secs(30));
        s.clipboard_copied(9, t0 + Duration::from_secs(40));
        assert_eq!(s.clipboard_due(t0 + Duration::from_secs(35)), None);
        assert_eq!(s.clipboard_due(t0 + Duration::from_secs(40)), Some(9));
    }
}
