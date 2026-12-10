//! Estado abierto o bloqueado, inactividad y borrado diferido del portapapeles.
//! No toca el reloj ni el portapapeles: recibe `now` y devuelve lo que hay que hacer.
use std::time::{Duration, Instant};

use crate::{model::VaultError, storage::VaultFile};

pub struct Session {
    file: Option<VaultFile>,
    last_activity: Instant,
    lock_after: Duration,
    /// Secuencia del portapapeles de la última contraseña copiada y cuándo borrarla.
    pending_clipboard: Option<(u32, Instant)>,
}

impl Session {
    pub fn new(lock_after: Duration, now: Instant) -> Session {
        Session { file: None, last_activity: now, lock_after, pending_clipboard: None }
    }

    pub fn unlock(&mut self, file: VaultFile, now: Instant) {
        self.file = Some(file);
        self.last_activity = now;
    }

    /// Cierra la bóveda. Devuelve la secuencia de una contraseña aún en el portapapeles.
    pub fn lock(&mut self) -> Option<u32> {
        // Al soltar la bóveda, los valores protegidos de `keepass` se borran de memoria.
        self.file = None;
        self.pending_clipboard.take().map(|(seq, _)| seq)
    }

    pub fn is_unlocked(&self) -> bool {
        self.file.is_some()
    }

    pub fn touch(&mut self, now: Instant) {
        self.last_activity = self.last_activity.max(now);
    }

    pub fn set_lock_after(&mut self, lock_after: Duration) {
        self.lock_after = lock_after;
    }

    pub fn is_expired(&self, now: Instant) -> bool {
        self.is_unlocked() && now.saturating_duration_since(self.last_activity) >= self.lock_after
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
    use crate::model::Credentials;

    const MIN: Duration = Duration::from_secs(60);

    fn file(dir: &tempfile::TempDir) -> VaultFile {
        let creds = Credentials::new("una clave maestra larga".into(), None).unwrap();
        VaultFile::create(&dir.path().join("v.kdbx"), creds).unwrap()
    }

    #[test]
    fn starts_locked() {
        let mut s = Session::new(5 * MIN, Instant::now());
        assert!(!s.is_unlocked());
        assert_eq!(s.file().err(), Some(VaultError::Locked));
    }

    #[test]
    fn expires_after_configured_minutes() {
        let dir = tempfile::tempdir().unwrap();
        let t0 = Instant::now();
        let mut s = Session::new(5 * MIN, t0);
        s.unlock(file(&dir), t0);
        assert!(!s.is_expired(t0 + 5 * MIN - Duration::from_secs(1)));
        assert!(s.is_expired(t0 + 5 * MIN));
        s.set_lock_after(10 * MIN);
        assert!(!s.is_expired(t0 + 5 * MIN));
    }

    #[test]
    fn locked_session_never_expires() {
        let s = Session::new(MIN, Instant::now());
        assert!(!s.is_expired(Instant::now() + 100 * MIN));
    }

    #[test]
    fn touch_resets_timer() {
        let dir = tempfile::tempdir().unwrap();
        let t0 = Instant::now();
        let mut s = Session::new(5 * MIN, t0);
        s.unlock(file(&dir), t0);
        s.touch(t0 + 4 * MIN);
        assert!(!s.is_expired(t0 + 8 * MIN));
        assert!(s.is_expired(t0 + 9 * MIN));
    }

    #[test]
    fn locked_session_rejects_vault_access() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Session::new(5 * MIN, Instant::now());
        s.unlock(file(&dir), Instant::now());
        assert!(s.file().is_ok());
        s.lock();
        assert!(!s.is_unlocked());
        assert_eq!(s.file().err(), Some(VaultError::Locked));
    }

    #[test]
    fn lock_clears_pending_secret() {
        let mut s = Session::new(5 * MIN, Instant::now());
        s.clipboard_copied(42, Instant::now() + MIN);
        assert_eq!(s.lock(), Some(42));
        assert_eq!(s.lock(), None);
    }

    #[test]
    fn clipboard_due_after_deadline_only_once() {
        let t0 = Instant::now();
        let mut s = Session::new(5 * MIN, t0);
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
