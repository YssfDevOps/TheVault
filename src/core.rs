//! Todo lo que hacen los comandos de la app, sin Tauri ni portapapeles: así se puede probar.
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use secrecy::{ExposeSecret, SecretString};
use serde::Serialize;
use uuid::Uuid;

use crate::{
    keyfile::{self, KeyStore},
    model::{Credentials, EntryInput, EntrySummary, VaultError},
    session::Session,
    settings::Settings,
    storage::{write_atomically, VaultFile},
    vault::Vault,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub open: bool,
    pub vault_path: Option<PathBuf>,
}

/// Rutas de la copia exportada.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Backup {
    pub vault: PathBuf,
    pub key: PathBuf,
}

/// Lo que el detalle muestra además del contenido de la entrada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryMeta {
    pub favorite: bool,
    pub modified: Option<chrono::NaiveDateTime>,
    /// Otros logins con la misma contraseña.
    pub reused: usize,
}

pub struct Core {
    session: Session,
    settings: Settings,
    settings_path: PathBuf,
}

impl Core {
    pub fn new(settings_path: PathBuf) -> Core {
        let settings = Settings::load(&settings_path);
        Core { session: Session::default(), settings, settings_path }
    }

    pub fn status(&self) -> Status {
        Status { open: self.session.is_open(), vault_path: self.settings.vault_path.clone() }
    }

    fn key_store(&self, vault: &Path) -> KeyStore {
        let dir = self.settings_path.parent().unwrap_or(Path::new("."));
        KeyStore::for_vault(dir, vault)
    }

    /// Abre la última bóveda con la clave que este PC guarda para ella.
    pub fn open_saved(&mut self) -> Result<(), VaultError> {
        let path = match &self.settings.vault_path {
            Some(p) if p.is_file() => p.clone(),
            _ => return Err(VaultError::NoVault),
        };
        let key = self.key_store(&path).load()?.ok_or(VaultError::MissingKey)?;
        let file = VaultFile::open(&path, Credentials::from_key(key))?;
        self.opened(file);
        Ok(())
    }

    /// Crea una bóveda con una clave nueva y la deja abierta.
    pub fn create_vault(&mut self, path: &Path) -> Result<(), VaultError> {
        if path.exists() {
            return Err(VaultError::Invalid("Ya existe un archivo con ese nombre".into()));
        }
        let key = keyfile::generate()?;
        let store = self.key_store(path);
        // Si ya había una clave para esta ruta (la bóveda puede estar en un USB sin montar),
        // se aparta en lugar de sobrescribirla.
        let previous = store.set_aside()?;
        // Primero la clave: nunca debe quedar una bóveda sin su clave guardada.
        let created = store
            .save(&key)
            .and_then(|()| VaultFile::create(path, Credentials::from_key(key)));
        match created {
            Ok(file) => {
                self.opened(file);
                Ok(())
            }
            Err(e) => {
                let _ = store.delete();
                if let Some(old) = previous {
                    let _ = store.restore(&old);
                }
                Err(e)
            }
        }
    }

    /// Abre una bóveda existente con su archivo clave y recuerda la clave en este PC.
    /// Sin archivo clave, usa la que este PC ya guarda para esa ruta.
    pub fn import_vault(&mut self, path: &Path, key_file: Option<&Path>) -> Result<(), VaultError> {
        let creds = match key_file {
            Some(k) => Credentials::new(SecretString::from(String::new()), Some(k))?,
            None => Credentials::from_key(self.key_store(path).load()?.ok_or(VaultError::MissingKey)?),
        };
        let file = VaultFile::open(path, creds)?;
        if let Some(key) = file.key_file() {
            self.key_store(path).save(key)?;
        }
        self.opened(file);
        Ok(())
    }

    fn opened(&mut self, file: VaultFile) {
        if self.settings.vault_path.as_deref() != Some(file.path()) {
            self.settings.vault_path = Some(file.path().to_path_buf());
            // Recordar la ruta es una comodidad: si falla, la bóveda se abre igual.
            let _ = self.settings.save(&self.settings_path);
        }
        self.session.open(file);
    }

    pub fn close(&mut self) -> Option<u32> {
        self.session.close()
    }

    /// Secuencia del portapapeles que toca borrar ahora, si hay.
    pub fn tick(&mut self, now: Instant) -> Option<u32> {
        self.session.clipboard_due(now)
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

    /// Copia de la bóveda en `dest` y su archivo clave al lado, con extensión `.keyx`.
    pub fn export(&mut self, dest: &Path) -> Result<Backup, VaultError> {
        let file = self.session.file()?;
        let key_path = dest.with_extension("keyx");
        if let Some(dir) = dest.parent() {
            std::fs::create_dir_all(dir)?;
        }
        file.export_to(dest)?;
        let key = file.key_file().ok_or_else(|| VaultError::Invalid("La bóveda no tiene archivo clave".into()))?;
        write_atomically(&key_path, key.expose_secret(), false)?;
        Ok(Backup { vault: dest.to_path_buf(), key: key_path })
    }

    /// Texto a copiar de una entrada: `password`, `username`, `command`, `secret`, `key_id`,
    /// `note` o `url`.
    /// Un dato vacío es un error: copiar «nada» borraría el portapapeles sin avisar.
    pub fn copy_text(&mut self, id: Uuid, what: &str) -> Result<String, VaultError> {
        let wrong = || VaultError::Invalid("Esa entrada no tiene ese dato".into());
        let text = match (self.get(id)?, what) {
            (EntryInput::Login(l), "password") => l.password.clone(),
            (EntryInput::Login(l), "username") => l.username.clone(),
            (EntryInput::Login(l), "url") => l.url.clone(),
            (EntryInput::Codes(c), "username") => c.account.clone(),
            (EntryInput::ApiKey(a), "secret") => a.secret.clone(),
            (EntryInput::ApiKey(a), "key_id") => a.key_id.clone(),
            (EntryInput::ApiKey(a), "url") => a.url.clone(),
            (EntryInput::Command(c), "command") => c.command.clone(),
            (EntryInput::Note(n), "note") => n.text.clone(),
            _ => return Err(wrong()),
        };
        if text.trim().is_empty() {
            let name = match what {
                "password" => "contraseña",
                "username" => "usuario",
                "url" => "dirección",
                "key_id" => "ID",
                "note" => "texto",
                _ => "ese dato",
            };
            return Err(VaultError::Invalid(format!("Esta entrada no tiene {name}")));
        }
        Ok(text)
    }

    /// El código número `index` de una entrada de códigos de respaldo.
    pub fn code(&mut self, id: Uuid, index: usize) -> Result<String, VaultError> {
        match self.get(id)? {
            EntryInput::Codes(c) => c.codes.get(index).cloned().ok_or(VaultError::NotFound),
            _ => Err(VaultError::Invalid("Esa entrada no tiene códigos".into())),
        }
    }

    /// Devuelve el primer código sin usar y lo marca como usado.
    pub fn use_next_code(&mut self, id: Uuid) -> Result<String, VaultError> {
        let next = self.session.file()?.vault.next_code(id)?;
        let (index, code) = next.ok_or_else(|| VaultError::Invalid("No quedan códigos sin usar".into()))?;
        self.change(|v| v.set_code_used(id, index, true))?;
        Ok(code)
    }

    pub fn set_code_used(&mut self, id: Uuid, index: usize, used: bool) -> Result<(), VaultError> {
        self.change(|v| v.set_code_used(id, index, used))
    }

    pub fn set_favorite(&mut self, id: Uuid, favorite: bool) -> Result<(), VaultError> {
        self.change(|v| v.set_favorite(id, favorite))
    }

    /// Datos de la entrada que no son su contenido: favorita, fecha y contraseña repetida.
    pub fn meta(&mut self, id: Uuid) -> Result<EntryMeta, VaultError> {
        let vault = &self.session.file()?.vault;
        Ok(EntryMeta {
            favorite: vault.is_favorite(id),
            modified: vault.modified(id),
            reused: vault.password_reuse(id),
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
        self.settings = settings;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{CommandInput, Interpreter, LoginInput};

    struct Env {
        dir: tempfile::TempDir,
        core: Core,
    }

    fn env() -> Env {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::new(dir.path().join("ajustes").join("settings.json"));
        Env { dir, core }
    }

    impl Env {
        fn vault(&self) -> PathBuf {
            self.dir.path().join("v.kdbx")
        }
        fn created(mut self) -> Env {
            let p = self.vault();
            self.core.create_vault(&p).unwrap();
            self
        }
        fn fresh_core(&self) -> Core {
            Core::new(self.dir.path().join("ajustes").join("settings.json"))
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
    fn nothing_to_open_at_first() {
        let mut e = env();
        assert_eq!(e.core.status(), Status { open: false, vault_path: None });
        assert_eq!(e.core.open_saved().err(), Some(VaultError::NoVault));
    }

    #[test]
    fn created_vault_opens_by_itself_next_time() {
        let mut e = env().created();
        assert_eq!(e.core.status(), Status { open: true, vault_path: Some(e.vault()) });
        let id = e.core.add(login("p1")).unwrap();

        let mut next = e.fresh_core();
        assert!(!next.status().open);
        next.open_saved().unwrap();
        assert_eq!(next.get(id).unwrap(), login("p1"));
    }

    #[test]
    fn missing_vault_file_is_no_vault() {
        let e = env().created();
        std::fs::remove_file(e.vault()).unwrap();
        assert_eq!(e.fresh_core().open_saved().err(), Some(VaultError::NoVault));
    }

    #[test]
    fn missing_key_is_reported() {
        let e = env().created();
        KeyStore::for_vault(&e.dir.path().join("ajustes"), &e.vault()).delete().unwrap();
        assert_eq!(e.fresh_core().open_saved().err(), Some(VaultError::MissingKey));
    }

    #[test]
    fn create_refuses_an_existing_file() {
        let mut e = env();
        std::fs::write(e.vault(), b"no tocar").unwrap();
        let p = e.vault();
        assert!(matches!(e.core.create_vault(&p), Err(VaultError::Invalid(_))));
        assert_eq!(std::fs::read(e.vault()).unwrap(), b"no tocar");
        assert!(!e.core.status().open);
    }

    #[test]
    fn creating_a_second_vault_keeps_the_first_key() {
        let mut e = env().created();
        let second = e.dir.path().join("otra.kdbx");
        e.core.create_vault(&second).unwrap();
        let mut c = e.fresh_core();
        c.import_vault(&e.vault(), Some(Path::new("no-hace-falta"))).ok();
        // La primera sigue teniendo su clave guardada.
        let first_store = KeyStore::for_vault(&e.dir.path().join("ajustes"), &e.vault());
        assert!(first_store.load().unwrap().is_some());
    }

    #[test]
    fn import_with_key_file_then_opens_by_itself() {
        let mut a = env().created();
        let id = a.core.add(command()).unwrap();
        let backup = a.core.export(&a.dir.path().join("copia.kdbx")).unwrap();

        // Otro PC (otros ajustes): importa la copia con su archivo clave.
        let mut b = env();
        b.core.import_vault(&backup.vault, Some(backup.key.as_path())).unwrap();
        assert_eq!(b.core.get(id).unwrap(), command());
        let mut again = b.fresh_core();
        again.open_saved().unwrap();
        assert_eq!(again.status().vault_path, Some(backup.vault.clone()));
    }

    #[test]
    fn import_with_wrong_key_is_refused_and_not_remembered() {
        let a = env().created();
        let mut b = env();
        let wrong = b.dir.path().join("otra.keyx");
        std::fs::write(&wrong, keyfile::generate().unwrap().expose_secret()).unwrap();
        assert_eq!(b.core.import_vault(&a.vault(), Some(wrong.as_path())).err(), Some(VaultError::BadCredentials));
        assert!(!b.core.status().open);
        assert_eq!(b.fresh_core().open_saved().err(), Some(VaultError::NoVault));
    }

    fn keys_in(dir: &Path) -> Vec<Vec<u8>> {
        std::fs::read_dir(dir)
            .unwrap()
            .filter_map(|f| keyfile::unprotect(&std::fs::read(f.unwrap().path()).ok()?).ok())
            .map(|k| k.expose_secret().to_vec())
            .collect()
    }

    #[test]
    fn recreating_at_the_same_path_keeps_the_old_key() {
        let mut e = env().created();
        let ajustes = e.dir.path().join("ajustes");
        let old = KeyStore::for_vault(&ajustes, &e.vault()).load().unwrap().unwrap();
        // La bóveda desaparece un rato (USB sin montar) y se crea otra en la misma ruta.
        std::fs::rename(e.vault(), e.dir.path().join("fuera.kdbx")).unwrap();
        let p = e.vault();
        e.core.create_vault(&p).unwrap();
        assert!(keys_in(&ajustes).contains(&old.expose_secret().to_vec()));
    }

    #[test]
    fn open_existing_without_key_file_uses_the_saved_key() {
        let mut e = env().created();
        let id = e.core.add(login("p")).unwrap();
        // Se pierden los ajustes: la app ya no recuerda la ruta.
        std::fs::remove_file(e.dir.path().join("ajustes").join("settings.json")).unwrap();
        let mut c = e.fresh_core();
        assert_eq!(c.open_saved().err(), Some(VaultError::NoVault));
        c.import_vault(&e.vault(), None).unwrap();
        assert_eq!(c.get(id).unwrap(), login("p"));
        // Sin clave guardada ni archivo clave, lo dice.
        let other = env();
        let mut d = other.fresh_core();
        assert_eq!(d.import_vault(&e.vault(), None).err(), Some(VaultError::MissingKey));
    }

    #[test]
    fn changes_are_saved_immediately() {
        let mut e = env().created();
        let id = e.core.add(login("p1")).unwrap();
        e.core.update(id, login("p2")).unwrap();
        let mut next = e.fresh_core();
        next.open_saved().unwrap();
        assert_eq!(next.get(id).unwrap(), login("p2"));
        next.delete(id).unwrap();
        assert!(next.search("").unwrap().is_empty());
    }

    #[test]
    fn failed_save_rolls_back_memory() {
        let mut e = env().created();
        let kept = e.core.add(login("p1")).unwrap();
        // KeePassXC cambia el archivo por debajo.
        let mut other = e.fresh_core();
        other.open_saved().unwrap();
        other.add(command()).unwrap();

        assert_eq!(e.core.add(login("nueva")).err(), Some(VaultError::Conflict));
        assert_eq!(e.core.update(kept, login("cambiada")).err(), Some(VaultError::Conflict));
        assert_eq!(e.core.delete(kept).err(), Some(VaultError::Conflict));
        assert_eq!(e.core.search("").unwrap().len(), 1);
        assert_eq!(e.core.get(kept).unwrap(), login("p1"));
        e.core.reload().unwrap();
        assert_eq!(e.core.search("").unwrap().len(), 2);
    }

    #[test]
    fn closed_core_rejects_every_entry_command() {
        let mut e = env().created();
        let id = e.core.add(login("p")).unwrap();
        e.core.close();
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
    fn next_code_is_copied_once_and_saved() {
        use crate::model::CodesInput;
        let mut e = env().created();
        let id = e.core.add(EntryInput::Codes(CodesInput {
            title: "GitHub".into(),
            account: String::new(),
            codes: vec!["uno".into(), "dos".into()],
            used: vec![],
            notes: String::new(),
        })).unwrap();
        assert_eq!(e.core.use_next_code(id).unwrap(), "uno");
        let mut next = e.fresh_core();
        next.open_saved().unwrap();
        assert_eq!(next.use_next_code(id).unwrap(), "dos");
        assert!(matches!(next.use_next_code(id), Err(VaultError::Invalid(_))));
        next.set_code_used(id, 0, false).unwrap();
        assert_eq!(next.code(id, 1).unwrap(), "dos");
        assert_eq!(next.use_next_code(id).unwrap(), "uno");
    }

    #[test]
    fn meta_reports_favorite_and_reuse() {
        let mut e = env().created();
        let a = e.core.add(login("misma")).unwrap();
        e.core.add(login("misma")).unwrap();
        e.core.set_favorite(a, true).unwrap();
        let m = e.core.meta(a).unwrap();
        assert!(m.favorite && m.reused == 1 && m.modified.is_some());
        let mut next = e.fresh_core();
        next.open_saved().unwrap();
        assert!(next.meta(a).unwrap().favorite);
    }

    #[test]
    fn copying_an_empty_field_is_an_error() {
        let mut e = env().created();
        let id = e.core.add(EntryInput::Login(LoginInput {
            site: "x".into(),
            url: String::new(),
            username: String::new(),
            password: String::new(),
            notes: String::new(),
        })).unwrap();
        for (what, msg) in [("password", "contraseña"), ("username", "usuario"), ("url", "dirección")] {
            match e.core.copy_text(id, what) {
                Err(VaultError::Invalid(m)) => assert!(m.ends_with(msg), "{m}"),
                other => panic!("{what}: {other:?}"),
            }
        }
    }

    #[test]
    fn tick_clears_clipboard_after_configured_seconds() {
        let mut e = env().created();
        let t0 = Instant::now();
        e.core.password_copied(5, t0);
        assert_eq!(e.core.tick(t0 + Duration::from_secs(59)), None);
        assert_eq!(e.core.tick(t0 + Duration::from_secs(60)), Some(5));
        assert_eq!(e.core.tick(t0 + Duration::from_secs(61)), None);

        let s = Settings { clipboard_seconds: 5, ..e.core.settings() };
        e.core.set_settings(s.clone()).unwrap();
        e.core.password_copied(6, t0);
        assert_eq!(e.core.tick(t0 + Duration::from_secs(5)), Some(6));
        assert_eq!(e.fresh_core().settings(), s);
        let bad = Settings { clipboard_seconds: 1, ..s };
        assert!(matches!(e.core.set_settings(bad), Err(VaultError::Invalid(_))));
    }

    #[test]
    fn export_writes_vault_and_key_that_open_it() {
        let mut e = env().created();
        let id = e.core.add(login("p")).unwrap();
        let backup = e.core.export(&e.dir.path().join("copias").join("copia.kdbx")).unwrap();
        assert_eq!(backup.key, e.dir.path().join("copias").join("copia.keyx"));
        let creds = Credentials::new(SecretString::from(String::new()), Some(backup.key.as_path())).unwrap();
        assert_eq!(VaultFile::open(&backup.vault, creds).unwrap().vault.get(id).unwrap(), login("p"));
    }
}
