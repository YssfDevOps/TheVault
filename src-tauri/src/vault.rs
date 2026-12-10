use keepass::{
    config::{DatabaseConfig, DatabaseVersion, KdfConfig},
    db::{fields, DatabaseOpenError, Entry, EntryId, GroupId, Times},
    Database, DatabaseKey,
};
use secrecy::ExposeSecret;

use uuid::Uuid;

use crate::model::{
    CommandInput, Credentials, EntryInput, EntryKind, EntrySummary, Interpreter, LoginInput, VaultError,
};

pub(crate) const LOGINS: &str = "Logins";
pub(crate) const COMMANDS: &str = "Comandos";
const MIN_MASTER_CHARS: usize = 12;

#[derive(Clone)]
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

    pub fn add(&mut self, input: EntryInput) -> Result<Uuid, VaultError> {
        validate(&input)?;
        let group_name = match input {
            EntryInput::Login(_) => LOGINS,
            EntryInput::Command(_) => COMMANDS,
        };
        let group_id = self.ensure_group(group_name);
        let mut group = self.db.group_mut(group_id).ok_or(VaultError::NotFound)?;
        let mut entry = group.add_entry();
        write_entry(&mut entry, &input);
        Ok(entry.id().uuid())
    }

    pub fn update(&mut self, id: Uuid, input: EntryInput) -> Result<(), VaultError> {
        validate(&input)?;
        let current = self.kind_of(EntryId::from_uuid(id)).ok_or(VaultError::NotFound)?;
        if current != kind(&input) {
            return Err(VaultError::Invalid("No se puede cambiar el tipo de una entrada".into()));
        }
        let mut entry = self.db.entry_mut(EntryId::from_uuid(id)).ok_or(VaultError::NotFound)?;
        // La versión anterior queda en el historial, como hace KeePass.
        let mut tracked = entry.track_changes();
        write_entry(&mut tracked, &input);
        tracked.times.last_modification = Some(Times::now());
        Ok(())
    }

    pub fn delete(&mut self, id: Uuid) -> Result<(), VaultError> {
        self.db
            .entry_mut(EntryId::from_uuid(id))
            .ok_or(VaultError::NotFound)?
            .remove();
        Ok(())
    }

    pub fn get(&self, id: Uuid) -> Result<EntryInput, VaultError> {
        let eid = EntryId::from_uuid(id);
        let kind = self.kind_of(eid).ok_or(VaultError::NotFound)?;
        let entry = self.db.entry(eid).ok_or(VaultError::NotFound)?;
        let field = |key: &str| entry.get(key).unwrap_or_default().to_string();
        Ok(match kind {
            EntryKind::Login => EntryInput::Login(LoginInput {
                site: field(fields::TITLE),
                url: field(fields::URL),
                username: field(fields::USERNAME),
                password: field(fields::PASSWORD),
                notes: field(fields::NOTES),
            }),
            EntryKind::Command => EntryInput::Command(CommandInput {
                title: field(fields::TITLE),
                command: field(FIELD_COMMAND),
                interpreter: Interpreter::parse(&field(FIELD_INTERPRETER)),
                tags: entry.tags.clone(),
                description: field(fields::NOTES),
            }),
        })
    }

    /// Busca por título, usuario, URL, notas, etiquetas y texto del comando; nunca por contraseña.
    /// Cada palabra de la consulta debe aparecer. Sin distinguir mayúsculas ni tildes.
    pub fn search(&self, query: &str) -> Vec<EntrySummary> {
        let terms: Vec<String> = fold(query).split_whitespace().map(str::to_string).collect();
        let mut out: Vec<EntrySummary> = self
            .db
            .iter_all_entries()
            .filter_map(|entry| {
                let kind = self.kind_of(entry.id())?;
                let get = |key: &str| entry.get(key).unwrap_or_default();
                let mut haystack = vec![get(fields::TITLE), get(fields::NOTES)];
                haystack.extend(entry.tags.iter().map(String::as_str));
                match kind {
                    EntryKind::Login => haystack.extend([get(fields::USERNAME), get(fields::URL)]),
                    EntryKind::Command => haystack.push(get(FIELD_COMMAND)),
                }
                let haystack = fold(&haystack.join("\n"));
                if !terms.iter().all(|t| haystack.contains(t.as_str())) {
                    return None;
                }
                Some(EntrySummary {
                    id: entry.id().uuid(),
                    kind,
                    title: get(fields::TITLE).to_string(),
                    subtitle: match kind {
                        EntryKind::Login => get(fields::USERNAME).to_string(),
                        EntryKind::Command => get(fields::NOTES).lines().next().unwrap_or("").to_string(),
                    },
                    tags: entry.tags.clone(),
                    interpreter: (kind == EntryKind::Command)
                        .then(|| Interpreter::parse(get(FIELD_INTERPRETER))),
                })
            })
            .collect();
        out.sort_by_cached_key(|s| (fold(&s.title), s.title.clone(), s.id));
        out
    }

    fn top_group(&self, name: &str) -> Option<GroupId> {
        self.db.root().groups().find(|g| g.name == name).map(|g| g.id())
    }

    fn ensure_group(&mut self, name: &str) -> GroupId {
        if let Some(id) = self.top_group(name) {
            return id;
        }
        let mut root = self.db.root_mut();
        let mut group = root.add_group();
        group.name = name.into();
        group.id()
    }

    /// `None` si la entrada no existe o está en la papelera de KeePass.
    fn kind_of(&self, id: EntryId) -> Option<EntryKind> {
        let commands = self.top_group(COMMANDS);
        let recycle = self.db.meta.recyclebin_uuid;
        let mut group = Some(self.db.entry(id)?.parent().id());
        let mut kind = EntryKind::Login;
        while let Some(gid) = group {
            if Some(gid.uuid()) == recycle {
                return None;
            }
            if Some(gid) == commands {
                kind = EntryKind::Command;
            }
            group = self.db.group(gid)?.parent().map(|p| p.id());
        }
        Some(kind)
    }
}

const FIELD_COMMAND: &str = "Command";
const FIELD_INTERPRETER: &str = "Interpreter";

fn kind(input: &EntryInput) -> EntryKind {
    match input {
        EntryInput::Login(_) => EntryKind::Login,
        EntryInput::Command(_) => EntryKind::Command,
    }
}

fn validate(input: &EntryInput) -> Result<(), VaultError> {
    let missing = |s: &str, what: &str| {
        if s.trim().is_empty() {
            Err(VaultError::Invalid(format!("Falta {what}")))
        } else {
            Ok(())
        }
    };
    match input {
        EntryInput::Login(l) => missing(&l.site, "el sitio"),
        EntryInput::Command(c) => {
            missing(&c.title, "el título")?;
            missing(&c.command, "el comando")
        }
    }
}

fn set_optional(entry: &mut Entry, key: &str, value: &str) {
    if value.is_empty() {
        entry.fields.remove(key);
    } else {
        entry.set_unprotected(key, value);
    }
}

fn write_entry(entry: &mut Entry, input: &EntryInput) {
    match input {
        EntryInput::Login(l) => {
            entry.set_unprotected(fields::TITLE, l.site.trim());
            set_optional(entry, fields::URL, l.url.trim());
            entry.set_unprotected(fields::USERNAME, l.username.as_str());
            entry.set_protected(fields::PASSWORD, l.password.as_str());
            set_optional(entry, fields::NOTES, &l.notes);
        }
        EntryInput::Command(c) => {
            entry.set_unprotected(fields::TITLE, c.title.trim());
            // Protegido: puede contener tokens o rutas sensibles.
            entry.set_protected(FIELD_COMMAND, c.command.as_str());
            entry.set_unprotected(FIELD_INTERPRETER, c.interpreter.as_str());
            set_optional(entry, fields::NOTES, &c.description);
            let mut tags: Vec<String> = Vec::new();
            for tag in c.tags.iter().map(|t| t.trim()).filter(|t| !t.is_empty()) {
                if !tags.iter().any(|t| t == tag) {
                    tags.push(tag.to_string());
                }
            }
            entry.tags = tags;
        }
    }
}

/// Minúsculas y sin tildes, para buscar como lo haría una persona.
fn fold(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' | 'ã' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            c => c,
        })
        .collect()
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

#[cfg(test)]
mod entry_tests {
    use super::*;
    use crate::model::{CommandInput, EntryKind, Interpreter, LoginInput};
    use keepass::db::fields;

    const PASSWORD: &str = "correcta-caballo-ñ";

    fn creds() -> Credentials {
        Credentials::new(PASSWORD.into(), None).unwrap()
    }

    fn reopen(vault: &Vault) -> Vault {
        let c = creds();
        Vault::from_bytes(&vault.to_bytes(&c).unwrap(), &c).unwrap()
    }

    pub(crate) fn login(site: &str, user: &str, pass: &str) -> EntryInput {
        EntryInput::Login(LoginInput {
            site: site.into(),
            url: format!("https://{site}"),
            username: user.into(),
            password: pass.into(),
            notes: "cuenta personal".into(),
        })
    }

    pub(crate) fn command(title: &str, cmd: &str, tags: &[&str]) -> EntryInput {
        EntryInput::Command(CommandInput {
            title: title.into(),
            command: cmd.into(),
            interpreter: Interpreter::Bash,
            tags: tags.iter().map(|t| t.to_string()).collect(),
            description: "Limpia la caché".into(),
        })
    }

    #[test]
    fn login_roundtrip() {
        let mut v = Vault::create(&creds()).unwrap();
        let input = login("github.com", "yo@correo.es", "s3cr3t!");
        let id = v.add(input.clone()).unwrap();
        assert_eq!(reopen(&v).get(id).unwrap(), input);
    }

    #[test]
    fn command_roundtrip() {
        let mut v = Vault::create(&creds()).unwrap();
        let input = command(
            "Borrar caché ñ",
            "Get-ChildItem \"C:\\Temp\" |\n  Remove-Item -Recurse 'año'",
            &["limpieza", "windows"],
        );
        let id = v.add(input.clone()).unwrap();
        let back = reopen(&v);
        assert_eq!(back.get(id).unwrap(), input);
        let summary = back.search("").into_iter().find(|s| s.id == id).unwrap();
        assert_eq!(summary.kind, EntryKind::Command);
        assert_eq!(summary.interpreter, Some(Interpreter::Bash));
    }

    #[test]
    fn update_and_delete() {
        let mut v = Vault::create(&creds()).unwrap();
        let id = v.add(login("a.com", "u", "p1")).unwrap();
        v.update(id, login("a.com", "u", "p2")).unwrap();
        assert_eq!(v.get(id).unwrap(), login("a.com", "u", "p2"));
        assert!(matches!(v.update(id, command("t", "c", &[])), Err(VaultError::Invalid(_))));
        v.delete(id).unwrap();
        assert_eq!(v.get(id).err(), Some(VaultError::NotFound));
        assert_eq!(v.delete(id).err(), Some(VaultError::NotFound));
        assert!(reopen(&v).search("").is_empty());
    }

    #[test]
    fn empty_required_fields_are_invalid() {
        let mut v = Vault::create(&creds()).unwrap();
        assert!(matches!(v.add(login("  ", "u", "p")), Err(VaultError::Invalid(_))));
        assert!(matches!(v.add(command("t", " \n", &[])), Err(VaultError::Invalid(_))));
    }

    #[test]
    fn search_ignores_case_and_accents() {
        let mut v = Vault::create(&creds()).unwrap();
        let id = v.add(command("Configuración del Módem", "ipconfig", &[])).unwrap();
        for q in ["configuracion", "MODEM", "  módem ", "Configuración del módem"] {
            assert_eq!(v.search(q).iter().map(|s| s.id).collect::<Vec<_>>(), [id], "{q}");
        }
        assert!(v.search("router").is_empty());
    }

    #[test]
    fn search_matches_tags_and_command_text() {
        let mut v = Vault::create(&creds()).unwrap();
        let a = v.add(command("Uno", "docker system prune", &["contenedores"])).unwrap();
        let b = v.add(login("Banco", "titular", "x")).unwrap();
        assert_eq!(v.search("prune")[0].id, a);
        assert_eq!(v.search("contenedor")[0].id, a);
        assert_eq!(v.search("titular")[0].id, b);
        // Varias palabras: todas deben aparecer.
        assert_eq!(v.search("docker contenedores").len(), 1);
        assert!(v.search("docker banco").is_empty());
    }

    #[test]
    fn search_never_matches_passwords() {
        let mut v = Vault::create(&creds()).unwrap();
        v.add(login("x.com", "u", "zanahoria-secreta")).unwrap();
        assert!(v.search("zanahoria").is_empty());
    }

    #[test]
    fn search_sorts_by_title() {
        let mut v = Vault::create(&creds()).unwrap();
        v.add(login("zeta.com", "u", "p")).unwrap();
        v.add(command("árbol", "c", &[])).unwrap();
        v.add(login("Beta", "u", "p")).unwrap();
        let titles: Vec<_> = v.search("").into_iter().map(|s| s.title).collect();
        assert_eq!(titles, ["árbol", "Beta", "zeta.com"]);
    }

    #[test]
    fn summary_json_has_no_secret() {
        let mut v = Vault::create(&creds()).unwrap();
        v.add(login("x.com", "u", "zanahoria-secreta")).unwrap();
        v.add(command("Token", "curl -H 'Bearer berenjena'", &[])).unwrap();
        let json = serde_json::to_string(&v.search("")).unwrap();
        assert!(!json.contains("zanahoria") && !json.contains("berenjena"), "{json}");
    }

    #[test]
    fn unknown_groups_and_fields_survive_save() {
        let mut v = Vault::create(&creds()).unwrap();
        // Simula una bóveda editada con KeePassXC: grupo propio y campo personalizado.
        let foreign = {
            let mut root = v.db.root_mut();
            let mut group = root.add_group();
            group.name = "Personal".into();
            let mut e = group.add_entry();
            e.set_unprotected(fields::TITLE, "Router");
            e.set_protected(fields::PASSWORD, "vieja");
            e.set_protected("PIN", "1234");
            e.id().uuid()
        };
        let v2 = reopen(&v);
        let mut v2 = v2;
        assert_eq!(v2.search("router")[0].kind, EntryKind::Login);
        v2.update(foreign, login("Router", "admin", "nueva")).unwrap();
        let v3 = reopen(&v2);
        let entry = v3.db.entry(keepass::db::EntryId::from_uuid(foreign)).unwrap();
        assert_eq!(entry.get("PIN"), Some("1234"));
        assert_eq!(entry.parent().name, "Personal");
        assert_eq!(entry.get_password(), Some("nueva"));
        assert!(v3.db.root().group_by_name("Personal").is_some());
    }

    #[test]
    fn update_keeps_previous_version_in_history() {
        let mut v = Vault::create(&creds()).unwrap();
        let id = v.add(login("a.com", "u", "p1")).unwrap();
        v.update(id, login("a.com", "u", "p2")).unwrap();
        let back = reopen(&v);
        let entry = back.db.entry(keepass::db::EntryId::from_uuid(id)).unwrap();
        let history = entry.history.as_ref().unwrap().get_entries();
        assert_eq!(history[0].get_password(), Some("p1"));
    }
}
