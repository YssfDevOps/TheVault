//! Todo lo que hacen los comandos de la app, sin Tauri ni portapapeles: así se puede probar.
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use secrecy::SecretString;
use serde::Serialize;
use uuid::Uuid;

use crate::{
    model::{Credentials, EntryInput, EntrySummary, VaultError},
    session::Session,
    settings::Settings,
    storage::VaultFile,
    vault::Vault,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub unlocked: bool,
    pub vault_path: Option<PathBuf>,
    pub vault_exists: bool,
}

/// Lo que el temporizador debe hacer en este instante.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Tick {
    pub locked: bool,
    pub clear_clipboard: Option<u32>,
}

pub struct Core {
    session: Session,
    settings: Settings,
    settings_path: PathBuf,
}

impl Core {
    pub fn new(settings_path: PathBuf, now: Instant) -> Core {
        let settings = Settings::load(&settings_path);
        let session = Session::new(lock_after(&settings), now);
        Core { session, settings, settings_path }
    }

    pub fn status(&self) -> Status {
        Status {
            unlocked: self.session.is_unlocked(),
            vault_exists: self.settings.vault_path.as_deref().is_some_and(Path::is_file),
            vault_path: self.settings.vault_path.clone(),
        }
    }

    pub fn create_vault(
        &mut self,
        path: &Path,
        password: SecretString,
        key_file: Option<&Path>,
        now: Instant,
    ) -> Result<(), VaultError> {
        let file = VaultFile::create(path, Credentials::new(password, key_file)?)?;
        self.opened(file, now);
        Ok(())
    }

    pub fn unlock(
        &mut self,
        path: &Path,
        password: SecretString,
        key_file: Option<&Path>,
        now: Instant,
    ) -> Result<(), VaultError> {
        let file = VaultFile::open(path, Credentials::new(password, key_file)?)?;
        self.opened(file, now);
        Ok(())
    }

    fn opened(&mut self, file: VaultFile, now: Instant) {
        if self.settings.vault_path.as_deref() != Some(file.path()) {
            self.settings.vault_path = Some(file.path().to_path_buf());
            // Recordar la ruta es una comodidad: si falla, la bóveda se abre igual.
            let _ = self.settings.save(&self.settings_path);
        }
        self.session.unlock(file, now);
    }

    pub fn lock(&mut self) -> Option<u32> {
        self.session.lock()
    }

    pub fn touch(&mut self, now: Instant) {
        self.session.touch(now);
    }

    pub fn tick(&mut self, now: Instant) -> Tick {
        if self.session.is_expired(now) {
            return Tick { locked: true, clear_clipboard: self.session.lock() };
        }
        Tick { locked: false, clear_clipboard: self.session.clipboard_due(now) }
    }

    pub fn search(&mut self, query: &str) -> Result<Vec<EntrySummary>, VaultError> {
        Ok(self.session.file()?.vault.search(query))
    }

    pub fn get(&mut self, id: Uuid) -> Result<EntryInput, VaultError> {
        self.session.file()?.vault.get(id)
    }

    pub fn add(&mut self, input: EntryInput) -> Result<Uuid, VaultError> {
        self.change(|v| v.add(input))
    }

    pub fn update(&mut self, id: Uuid, input: EntryInput) -> Result<(), VaultError> {
        self.change(|v| v.update(id, input))
    }

    pub fn delete(&mut self, id: Uuid) -> Result<(), VaultError> {
        self.change(|v| v.delete(id))
    }

    /// Aplica un cambio y lo guarda. Si no se puede guardar, deshace el cambio en memoria:
    /// lo que se ve coincide siempre con lo que hay en el disco.
    fn change<T>(&mut self, f: impl FnOnce(&mut Vault) -> Result<T, VaultError>) -> Result<T, VaultError> {
        let file = self.session.file()?;
        let before = file.vault.clone();
        let out = f(&mut file.vault)?;
        if let Err(e) = file.save() {
            file.vault = before;
            return Err(e);
        }
        Ok(out)
    }

    pub fn reload(&mut self) -> Result<(), VaultError> {
        self.session.file()?.reload()
    }

    pub fn export(&mut self, dest: &Path) -> Result<(), VaultError> {
        self.session.file()?.export_to(dest)
    }

    /// Texto a copiar: `password`, `username` o `command` de la entrada.
    pub fn copy_text(&mut self, id: Uuid, what: &str) -> Result<String, VaultError> {
        let wrong = || VaultError::Invalid("Esa entrada no tiene ese dato".into());
        Ok(match (self.get(id)?, what) {
            (EntryInput::Login(l), "password") => l.password.clone(),
            (EntryInput::Login(l), "username") => l.username.clone(),
            (EntryInput::Command(c), "command") => c.command.clone(),
            _ => return Err(wrong()),
        })
    }

    pub fn password_copied(&mut self, sequence: u32, now: Instant) {
        let after = Duration::from_secs(self.settings.clipboard_seconds.into());
        self.session.clipboard_copied(sequence, now + after);
    }

    pub fn settings(&self) -> Settings {
        self.settings.clone()
    }

    pub fn set_settings(&mut self, settings: Settings) -> Result<(), VaultError> {
        settings.save(&self.settings_path)?;
        self.session.set_lock_after(lock_after(&settings));
        self.settings = settings;
        Ok(())
    }
}

fn lock_after(settings: &Settings) -> Duration {
    Duration::from_secs(u64::from(settings.lock_minutes) * 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{CommandInput, Interpreter, LoginInput};

    const MASTER: &str = "una clave maestra larga";

    struct Env {
        dir: tempfile::TempDir,
        core: Core,
        t0: Instant,
    }

    fn env() -> Env {
        let dir = tempfile::tempdir().unwrap();
        let t0 = Instant::now();
        let core = Core::new(dir.path().join("settings.json"), t0);
        Env { dir, core, t0 }
    }

    impl Env {
        fn vault(&self) -> PathBuf {
            self.dir.path().join("v.kdbx")
        }
        fn created(mut self) -> Env {
            let p = self.vault();
            self.core.create_vault(&p, MASTER.into(), None, self.t0).unwrap();
            self
        }
    }

    fn login(pass: &str) -> EntryInput {
        EntryInput::Login(LoginInput {
            site: "web.es".into(),
            url: String::new(),
            username: "yo".into(),
            password: pass.into(),
            notes: String::new(),
        })
    }

    fn command() -> EntryInput {
        EntryInput::Command(CommandInput {
            title: "Procesos".into(),
            command: "Get-Process".into(),
            interpreter: Interpreter::PowerShell,
            tags: vec![],
            description: String::new(),
        })
    }

    #[test]
    fn create_unlocks_and_remembers_path() {
        let e = env().created();
        assert_eq!(
            e.core.status(),
            Status { unlocked: true, vault_path: Some(e.vault()), vault_exists: true }
        );
        let reloaded = Core::new(e.dir.path().join("settings.json"), e.t0);
        assert_eq!(reloaded.status().vault_path, Some(e.vault()));
        assert!(!reloaded.status().unlocked);
    }

    #[test]
    fn unlock_with_wrong_password_stays_locked() {
        let mut e = env().created();
        e.core.lock();
        let p = e.vault();
        let err = e.core.unlock(&p, "incorrecta-incorrecta".into(), None, e.t0).err();
        assert_eq!(err, Some(VaultError::BadCredentials));
        assert!(!e.core.status().unlocked);
        e.core.unlock(&p, MASTER.into(), None, e.t0).unwrap();
        assert!(e.core.status().unlocked);
    }

    #[test]
    fn changes_are_saved_immediately() {
        let mut e = env().created();
        let id = e.core.add(login("p1")).unwrap();
        e.core.update(id, login("p2")).unwrap();
        e.core.lock();
        let p = e.vault();
        e.core.unlock(&p, MASTER.into(), None, e.t0).unwrap();
        assert_eq!(e.core.get(id).unwrap(), login("p2"));
        e.core.delete(id).unwrap();
        assert!(e.core.search("").unwrap().is_empty());
    }

    #[test]
    fn failed_save_rolls_back_memory() {
        let mut e = env().created();
        let kept = e.core.add(login("p1")).unwrap();
        // KeePassXC cambia el archivo por debajo.
        let creds = Credentials::new(MASTER.into(), None).unwrap();
        let mut other = VaultFile::open(&e.vault(), creds).unwrap();
        other.vault.add(command()).unwrap();
        other.save().unwrap();

        assert_eq!(e.core.add(login("nueva")).err(), Some(VaultError::Conflict));
        assert_eq!(e.core.update(kept, login("cambiada")).err(), Some(VaultError::Conflict));
        assert_eq!(e.core.delete(kept).err(), Some(VaultError::Conflict));
        // En memoria sigue lo mismo que se guardó por última vez.
        assert_eq!(e.core.search("").unwrap().len(), 1);
        assert_eq!(e.core.get(kept).unwrap(), login("p1"));
        // Recargar trae lo de fuera.
        e.core.reload().unwrap();
        assert_eq!(e.core.search("").unwrap().len(), 2);
    }

    #[test]
    fn locked_core_rejects_every_entry_command() {
        let mut e = env().created();
        let id = e.core.add(login("p")).unwrap();
        e.core.lock();
        assert_eq!(e.core.search("").err(), Some(VaultError::Locked));
        assert_eq!(e.core.get(id).err(), Some(VaultError::Locked));
        assert_eq!(e.core.add(login("p")).err(), Some(VaultError::Locked));
        assert_eq!(e.core.update(id, login("p")).err(), Some(VaultError::Locked));
        assert_eq!(e.core.delete(id).err(), Some(VaultError::Locked));
        assert_eq!(e.core.copy_text(id, "password").err(), Some(VaultError::Locked));
        assert_eq!(e.core.export(&e.dir.path().join("c.kdbx")).err(), Some(VaultError::Locked));
    }

    #[test]
    fn copy_text_picks_the_right_field() {
        let mut e = env().created();
        let l = e.core.add(login("secreta")).unwrap();
        let c = e.core.add(command()).unwrap();
        assert_eq!(e.core.copy_text(l, "password").unwrap(), "secreta");
        assert_eq!(e.core.copy_text(l, "username").unwrap(), "yo");
        assert_eq!(e.core.copy_text(c, "command").unwrap(), "Get-Process");
        assert!(matches!(e.core.copy_text(c, "password"), Err(VaultError::Invalid(_))));
        assert!(matches!(e.core.copy_text(l, "otra"), Err(VaultError::Invalid(_))));
    }

    #[test]
    fn tick_locks_after_inactivity_and_clears_clipboard() {
        let mut e = env().created();
        let t0 = e.t0;
        e.core.password_copied(5, t0);
        assert_eq!(e.core.tick(t0 + Duration::from_secs(19)), Tick::default());
        assert_eq!(e.core.tick(t0 + Duration::from_secs(20)), Tick { locked: false, clear_clipboard: Some(5) });
        e.core.touch(t0 + Duration::from_secs(60));
        e.core.password_copied(6, t0 + Duration::from_secs(60));
        // 5 min sin actividad desde t0+60 s: se bloquea y se borra lo pendiente.
        let tick = e.core.tick(t0 + Duration::from_secs(360));
        assert_eq!(tick, Tick { locked: true, clear_clipboard: Some(6) });
        assert!(!e.core.status().unlocked);
        assert_eq!(e.core.tick(t0 + Duration::from_secs(400)), Tick::default());
    }

    #[test]
    fn settings_change_lock_and_clipboard_times() {
        let mut e = env().created();
        let t0 = e.t0;
        let mut s = e.core.settings();
        s.lock_minutes = 1;
        s.clipboard_seconds = 5;
        e.core.set_settings(s.clone()).unwrap();
        e.core.password_copied(1, t0);
        assert_eq!(e.core.tick(t0 + Duration::from_secs(5)).clear_clipboard, Some(1));
        assert!(e.core.tick(t0 + Duration::from_secs(60)).locked);
        assert_eq!(Core::new(e.dir.path().join("settings.json"), t0).settings(), s);
        let bad = Settings { lock_minutes: 0, ..s };
        assert!(matches!(e.core.set_settings(bad), Err(VaultError::Invalid(_))));
    }

    #[test]
    fn export_writes_an_openable_copy() {
        let mut e = env().created();
        let id = e.core.add(login("p")).unwrap();
        let dest = e.dir.path().join("copia.kdbx");
        e.core.export(&dest).unwrap();
        let creds = Credentials::new(MASTER.into(), None).unwrap();
        assert_eq!(VaultFile::open(&dest, creds).unwrap().vault.get(id).unwrap(), login("p"));
    }
}
