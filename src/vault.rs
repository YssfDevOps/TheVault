use chrono::{NaiveDate, NaiveDateTime};
use keepass::{
    config::{DatabaseConfig, DatabaseVersion, KdfConfig},
    db::{fields, DatabaseOpenError, Entry, EntryId, GroupId, Times},
    Database, DatabaseKey,
};
use secrecy::ExposeSecret;

use uuid::Uuid;

use crate::model::{
    ApiKeyInput, CodesInput, CommandInput, Credentials, EntryInput, EntryKind, EntrySummary, Interpreter,
    LoginInput, NoteInput, VaultError,
};

pub(crate) const LOGINS: &str = "Logins";
pub(crate) const CODES: &str = "Códigos de respaldo";
pub(crate) const API_KEYS: &str = "Claves API";
pub(crate) const COMMANDS: &str = "Comandos";
pub(crate) const NOTES: &str = "Notas";

const FIELD_COMMAND: &str = "Command";
const FIELD_INTERPRETER: &str = "Interpreter";
const FIELD_CODES: &str = "Codes";
const FIELD_USED: &str = "UsedCodes";
const FIELD_FAVORITE: &str = "TheVault.Favorite";

/// Grupo de primer nivel donde vive cada tipo de entrada.
fn group_name(kind: EntryKind) -> &'static str {
    match kind {
        EntryKind::Login => LOGINS,
        EntryKind::Codes => CODES,
        EntryKind::ApiKey => API_KEYS,
        EntryKind::Command => COMMANDS,
        EntryKind::Note => NOTES,
    }
}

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

/// La bóveda se cifra con un archivo clave aleatorio de 256 bits: no hay contraseña que
/// adivinar, así que una KDF costosa solo haría lento abrir y guardar. Argon2id ligero.
fn kdbx4_config() -> DatabaseConfig {
    let mut config = DatabaseConfig::default();
    config.kdf_config = KdfConfig::Argon2id {
        iterations: 2,
        memory: 8 * 1024 * 1024,
        parallelism: 1,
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
        // Sin contraseña ni archivo clave no habría nada con qué cifrar.
        database_key(creds)?;
        let mut db = Database::with_config(kdbx4_config());
        db.meta.database_name = Some("The Vault".into());
        db.meta.recyclebin_enabled = Some(false);
        let mut root = db.root_mut();
        root.name = "The Vault".into();
        for kind in EntryKind::ALL {
            root.add_group().name = group_name(kind).into();
        }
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
        let input = normalize(input);
        validate(&input)?;
        let group_id = self.ensure_group(group_name(input.kind()));
        let mut group = self.db.group_mut(group_id).ok_or(VaultError::NotFound)?;
        let mut entry = group.add_entry();
        write_entry(&mut entry, &input);
        Ok(entry.id().uuid())
    }

    pub fn update(&mut self, id: Uuid, input: EntryInput) -> Result<(), VaultError> {
        let input = normalize(input);
        validate(&input)?;
        let current = self.kind_of(EntryId::from_uuid(id)).ok_or(VaultError::NotFound)?;
        if current != input.kind() {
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
            EntryKind::Codes => EntryInput::Codes(CodesInput {
                title: field(fields::TITLE),
                account: field(fields::USERNAME),
                codes: lines(entry.get(FIELD_CODES)),
                used: lines(entry.get(FIELD_USED)),
                notes: field(fields::NOTES),
            }),
            EntryKind::ApiKey => EntryInput::ApiKey(ApiKeyInput {
                title: field(fields::TITLE),
                key_id: field(fields::USERNAME),
                secret: field(fields::PASSWORD),
                url: field(fields::URL),
                expires: expiry(&entry),
                notes: field(fields::NOTES),
            }),
            EntryKind::Command => EntryInput::Command(CommandInput {
                title: field(fields::TITLE),
                command: field(FIELD_COMMAND),
                interpreter: Interpreter::parse(&field(FIELD_INTERPRETER)),
                tags: entry.tags.clone(),
                description: field(fields::NOTES),
            }),
            EntryKind::Note => EntryInput::Note(NoteInput { title: field(fields::TITLE), text: field(fields::NOTES) }),
        })
    }

    /// Busca por título, usuario, URL, notas, etiquetas y texto del comando; nunca por secretos
    /// (contraseñas, códigos, claves ni el texto de las notas seguras).
    /// Cada palabra de la consulta debe aparecer. Sin distinguir mayúsculas ni tildes.
    pub fn search(&self, query: &str) -> Vec<EntrySummary> {
        let terms: Vec<String> = fold(query).split_whitespace().map(str::to_string).collect();
        let mut out: Vec<EntrySummary> = self
            .db
            .iter_all_entries()
            .filter_map(|entry| {
                let kind = self.kind_of(entry.id())?;
                let get = |key: &str| entry.get(key).unwrap_or_default();
                let mut haystack = vec![get(fields::TITLE)];
                haystack.extend(entry.tags.iter().map(String::as_str));
                match kind {
                    EntryKind::Login | EntryKind::ApiKey => {
                        haystack.extend([get(fields::USERNAME), get(fields::URL), get(fields::NOTES)])
                    }
                    EntryKind::Codes => haystack.extend([get(fields::USERNAME), get(fields::NOTES)]),
                    EntryKind::Command => haystack.extend([get(FIELD_COMMAND), get(fields::NOTES)]),
                    EntryKind::Note => {}
                }
                let haystack = fold(&haystack.join("\n"));
                if !terms.iter().all(|t| haystack.contains(t.as_str())) {
                    return None;
                }
                Some(summary(&entry, kind))
            })
            .collect();
        out.sort_by_cached_key(|s| (natural_key(&s.title), s.title.clone(), s.id));
        out
    }

    /// Marca o desmarca una entrada como favorita. No crea historial: no cambia su contenido.
    pub fn set_favorite(&mut self, id: Uuid, favorite: bool) -> Result<(), VaultError> {
        self.kind_of(EntryId::from_uuid(id)).ok_or(VaultError::NotFound)?;
        let mut entry = self.db.entry_mut(EntryId::from_uuid(id)).ok_or(VaultError::NotFound)?;
        if favorite {
            entry.set_unprotected(FIELD_FAVORITE, "1");
        } else {
            entry.fields.remove(FIELD_FAVORITE);
        }
        Ok(())
    }

    /// Marca el código número `index` como usado o sin usar.
    pub fn set_code_used(&mut self, id: Uuid, index: usize, used: bool) -> Result<(), VaultError> {
        let EntryInput::Codes(mut c) = self.get(id)? else {
            return Err(VaultError::Invalid("Esa entrada no tiene códigos".into()));
        };
        let code = c.codes.get(index).cloned().ok_or(VaultError::NotFound)?;
        c.used.retain(|u| *u != code);
        if used {
            c.used.push(code);
        }
        let mut entry = self.db.entry_mut(EntryId::from_uuid(id)).ok_or(VaultError::NotFound)?;
        write_used(&mut entry, &c.codes, &c.used);
        Ok(())
    }

    /// El primer código sin usar, con su posición.
    pub fn next_code(&self, id: Uuid) -> Result<Option<(usize, String)>, VaultError> {
        let EntryInput::Codes(c) = self.get(id)? else {
            return Err(VaultError::Invalid("Esa entrada no tiene códigos".into()));
        };
        Ok(c.codes.iter().enumerate().find(|(_, code)| !c.used.contains(code)).map(|(i, code)| (i, code.clone())))
    }

    pub fn is_favorite(&self, id: Uuid) -> bool {
        self.db.entry(EntryId::from_uuid(id)).is_some_and(|e| e.get(FIELD_FAVORITE) == Some("1"))
    }

    /// Fecha de la última modificación (UTC).
    pub fn modified(&self, id: Uuid) -> Option<NaiveDateTime> {
        let e = self.db.entry(EntryId::from_uuid(id))?;
        e.times.last_modification.or(e.times.creation)
    }

    /// Cuántos otros logins usan la misma contraseña que este.
    pub fn password_reuse(&self, id: Uuid) -> usize {
        let Ok(EntryInput::Login(me)) = self.get(id) else { return 0 };
        if me.password.is_empty() {
            return 0;
        }
        self.db
            .iter_all_entries()
            .filter(|e| e.id().uuid() != id && self.kind_of(e.id()) == Some(EntryKind::Login))
            .filter(|e| e.get(fields::PASSWORD) == Some(me.password.as_str()))
            .count()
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

    /// El tipo lo decide el grupo de primer nivel donde está la entrada. Las de grupos
    /// propios (creados con KeePassXC) se tratan como logins.
    /// `None` si la entrada no existe o está en la papelera de KeePass.
    fn kind_of(&self, id: EntryId) -> Option<EntryKind> {
        let recycle = self.db.meta.recyclebin_uuid;
        let root = self.db.root().id();
        let mut group = self.db.entry(id)?.parent().id();
        loop {
            if Some(group.uuid()) == recycle {
                return None;
            }
            let g = self.db.group(group)?;
            match g.parent().map(|p| p.id()) {
                Some(parent) if parent == root => {
                    let kind = EntryKind::ALL.into_iter().find(|k| g.name == group_name(*k));
                    return Some(kind.unwrap_or(EntryKind::Login));
                }
                Some(parent) => group = parent,
                None => return Some(EntryKind::Login),
            }
        }
    }
}

fn summary(entry: &Entry, kind: EntryKind) -> EntrySummary {
    let get = |key: &str| entry.get(key).unwrap_or_default();
    let codes_left = (kind == EntryKind::Codes).then(|| {
        let codes = lines(entry.get(FIELD_CODES));
        let used = lines(entry.get(FIELD_USED));
        (codes.iter().filter(|c| !used.contains(c)).count(), codes.len())
    });
    EntrySummary {
        id: entry.id().uuid(),
        kind,
        title: get(fields::TITLE).to_string(),
        subtitle: match kind {
            EntryKind::Login | EntryKind::Codes => get(fields::USERNAME).to_string(),
            EntryKind::ApiKey if !get(fields::USERNAME).is_empty() => get(fields::USERNAME).to_string(),
            EntryKind::ApiKey => host(get(fields::URL)),
            EntryKind::Command => get(fields::NOTES).lines().next().unwrap_or("").to_string(),
            EntryKind::Note => String::new(),
        },
        tags: entry.tags.clone(),
        interpreter: (kind == EntryKind::Command).then(|| Interpreter::parse(get(FIELD_INTERPRETER))),
        favorite: get(FIELD_FAVORITE) == "1",
        codes_left,
        expires: if kind == EntryKind::ApiKey { expiry(entry) } else { None },
    }
}

/// "https://platform.openai.com/api-keys" → "platform.openai.com"
pub fn host(url: &str) -> String {
    let rest = url.trim().split_once("://").map_or(url.trim(), |(_, r)| r);
    rest.split(['/', '?', '#']).next().unwrap_or("").to_string()
}

fn lines(text: Option<&str>) -> Vec<String> {
    text.unwrap_or_default().lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect()
}

fn expiry(entry: &Entry) -> Option<NaiveDate> {
    (entry.times.expires == Some(true)).then(|| entry.times.expiry.date())
}

/// Quita espacios sobrantes, códigos repetidos y marcas de códigos que ya no están.
fn normalize(input: EntryInput) -> EntryInput {
    match input {
        EntryInput::Codes(mut c) => {
            let mut codes: Vec<String> = Vec::new();
            for code in c.codes.iter().map(|s| s.trim()).filter(|s| !s.is_empty()) {
                if !codes.iter().any(|x| x == code) {
                    codes.push(code.to_string());
                }
            }
            let mut used: Vec<String> = Vec::new();
            for u in c.used.iter().map(|s| s.trim()) {
                if codes.iter().any(|x| x == u) && !used.iter().any(|x| x == u) {
                    used.push(u.to_string());
                }
            }
            c.codes = codes;
            c.used = used;
            EntryInput::Codes(c)
        }
        other => other,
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
        EntryInput::Codes(c) => {
            missing(&c.title, "el servicio")?;
            if c.codes.is_empty() {
                return Err(VaultError::Invalid("Pega al menos un código".into()));
            }
            Ok(())
        }
        EntryInput::ApiKey(a) => {
            missing(&a.title, "el nombre")?;
            missing(&a.secret, "la clave")
        }
        EntryInput::Command(c) => {
            missing(&c.title, "el título")?;
            missing(&c.command, "el comando")
        }
        EntryInput::Note(n) => missing(&n.title, "el título"),
    }
}

fn set_optional(entry: &mut Entry, key: &str, value: &str) {
    if value.is_empty() {
        entry.fields.remove(key);
    } else {
        entry.set_unprotected(key, value);
    }
}

fn write_used(entry: &mut Entry, codes: &[String], used: &[String]) {
    let used: Vec<&str> = codes.iter().filter(|c| used.contains(c)).map(String::as_str).collect();
    if used.is_empty() {
        entry.fields.remove(FIELD_USED);
    } else {
        entry.set_protected(FIELD_USED, used.join("\n").as_str());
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
        EntryInput::Codes(c) => {
            entry.set_unprotected(fields::TITLE, c.title.trim());
            set_optional(entry, fields::USERNAME, c.account.trim());
            entry.set_protected(FIELD_CODES, c.codes.join("\n").as_str());
            write_used(entry, &c.codes, &c.used);
            set_optional(entry, fields::NOTES, &c.notes);
        }
        EntryInput::ApiKey(a) => {
            entry.set_unprotected(fields::TITLE, a.title.trim());
            set_optional(entry, fields::USERNAME, a.key_id.trim());
            // Una clave pegada suele traer un salto de línea o espacios al final.
            entry.set_protected(fields::PASSWORD, a.secret.trim());
            set_optional(entry, fields::URL, a.url.trim());
            set_optional(entry, fields::NOTES, &a.notes);
            match a.expires {
                Some(day) => {
                    entry.times.expires = Some(true);
                    entry.times.expiry = day.and_hms_opt(0, 0, 0).unwrap_or_default();
                }
                None => entry.times.expires = Some(false),
            }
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
        EntryInput::Note(n) => {
            entry.set_unprotected(fields::TITLE, n.title.trim());
            if n.text.is_empty() {
                entry.fields.remove(fields::NOTES);
            } else {
                entry.set_protected(fields::NOTES, n.text.as_str());
            }
        }
    }
}

/// Minúsculas y sin tildes, para buscar como lo haría una persona.
/// Clave para ordenar como una persona: sin acentos ni mayúsculas, y con los números por
/// su valor ("sitio2" antes que "sitio10").
fn natural_key(s: &str) -> String {
    let folded = fold(s);
    let mut out = String::with_capacity(folded.len() + 8);
    let mut digits = String::new();
    let flush = |digits: &mut String, out: &mut String| {
        if !digits.is_empty() {
            let trimmed = digits.trim_start_matches('0');
            out.push_str(&format!("{:0>20}", trimmed));
            digits.clear();
        }
    };
    for c in folded.chars() {
        if c.is_ascii_digit() {
            digits.push(c);
        } else {
            flush(&mut digits, &mut out);
            out.push(c);
        }
    }
    flush(&mut digits, &mut out);
    out
}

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
        assert_eq!(names, ["Logins", "Códigos de respaldo", "Claves API", "Comandos", "Notas"]);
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
    fn create_without_any_key_is_refused() {
        assert_eq!(Vault::create(&creds("")).err(), Some(VaultError::BadCredentials));
    }

    #[test]
    fn uses_kdbx4_argon2id() {
        let c = creds(PASSWORD);
        let bytes = Vault::create(&c).unwrap().to_bytes(&c).unwrap();
        let db = Database::parse(&bytes, DatabaseKey::new().with_password(PASSWORD)).unwrap();
        assert!(matches!(db.config.version, DatabaseVersion::KDB4(_)));
        match db.config.kdf_config {
            KdfConfig::Argon2id { iterations, memory, parallelism, .. } => {
                assert_eq!((iterations, memory, parallelism), (2, 8 * 1024 * 1024, 1));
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
    fn search_sorts_numbers_by_value() {
        let mut v = Vault::create(&creds()).unwrap();
        for t in ["sitio10.com", "sitio2.com", "sitio1.com", "Sitio 03"] {
            v.add(login(t, "u", "p")).unwrap();
        }
        let titles: Vec<_> = v.search("").into_iter().map(|s| s.title).collect();
        assert_eq!(titles, ["Sitio 03", "sitio1.com", "sitio2.com", "sitio10.com"]);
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

#[cfg(test)]
mod kind_tests {
    use super::*;
    use crate::model::{ApiKeyInput, CodesInput, NoteInput};

    fn creds() -> Credentials {
        Credentials::new("clave".into(), None).unwrap()
    }

    fn reopen(vault: &Vault) -> Vault {
        let c = creds();
        Vault::from_bytes(&vault.to_bytes(&c).unwrap(), &c).unwrap()
    }

    fn codes(list: &[&str], used: &[&str]) -> EntryInput {
        EntryInput::Codes(CodesInput {
            title: "Google".into(),
            account: "yo@gmail.com".into(),
            codes: list.iter().map(|s| s.to_string()).collect(),
            used: used.iter().map(|s| s.to_string()).collect(),
            notes: String::new(),
        })
    }

    fn api(expires: Option<NaiveDate>) -> EntryInput {
        EntryInput::ApiKey(ApiKeyInput {
            title: "OpenAI".into(),
            key_id: String::new(),
            secret: "sk-proj-abc123".into(),
            url: "https://platform.openai.com/api-keys".into(),
            expires,
            notes: "Proyecto personal".into(),
        })
    }

    #[test]
    fn every_kind_roundtrips_and_keeps_its_kind() {
        let mut v = Vault::create(&creds()).unwrap();
        let day = NaiveDate::from_ymd_opt(2027, 3, 1);
        let inputs = [
            codes(&["1111 2222", "3333 4444"], &["3333 4444"]),
            api(day),
            api(None),
            EntryInput::Note(NoteInput { title: "Wifi casa".into(), text: "contraseña: tortuga-42".into() }),
        ];
        let ids: Vec<Uuid> = inputs.iter().map(|i| v.add(i.clone()).unwrap()).collect();
        let back = reopen(&v);
        for (id, input) in ids.iter().zip(&inputs) {
            assert_eq!(&back.get(*id).unwrap(), input);
        }
        let kinds: Vec<EntryKind> = back.search("").iter().map(|s| s.kind).collect();
        assert_eq!(kinds.iter().filter(|k| **k == EntryKind::ApiKey).count(), 2);
        assert!(kinds.contains(&EntryKind::Codes) && kinds.contains(&EntryKind::Note));
    }

    #[test]
    fn codes_are_cleaned_and_used_marks_follow_the_codes() {
        let mut v = Vault::create(&creds()).unwrap();
        let id = v.add(codes(&[" 1111 ", "", "2222", "1111"], &["2222", "9999"])).unwrap();
        let EntryInput::Codes(c) = v.get(id).unwrap() else { panic!() };
        assert_eq!(c.codes, ["1111", "2222"]);
        assert_eq!(c.used, ["2222"]);
        assert!(matches!(v.add(codes(&[" ", ""], &[])), Err(VaultError::Invalid(_))));
    }

    #[test]
    fn marking_codes_and_next_code() {
        let mut v = Vault::create(&creds()).unwrap();
        let id = v.add(codes(&["a1", "b2", "c3"], &[])).unwrap();
        assert_eq!(v.next_code(id).unwrap(), Some((0, "a1".into())));
        v.set_code_used(id, 0, true).unwrap();
        v.set_code_used(id, 2, true).unwrap();
        assert_eq!(v.next_code(id).unwrap(), Some((1, "b2".into())));
        let back = reopen(&v);
        assert_eq!(back.search("google")[0].codes_left, Some((1, 3)));
        let mut back = back;
        back.set_code_used(id, 1, true).unwrap();
        assert_eq!(back.next_code(id).unwrap(), None);
        back.set_code_used(id, 0, false).unwrap();
        assert_eq!(back.next_code(id).unwrap(), Some((0, "a1".into())));
        assert_eq!(back.set_code_used(id, 9, true).err(), Some(VaultError::NotFound));
    }

    #[test]
    fn api_key_is_trimmed_and_summary_shows_host_and_expiry() {
        let mut v = Vault::create(&creds()).unwrap();
        let day = NaiveDate::from_ymd_opt(2027, 3, 1);
        let mut input = api(day);
        if let EntryInput::ApiKey(a) = &mut input {
            a.secret = "  sk-proj-abc123\r\n".into();
        }
        let id = v.add(input).unwrap();
        let EntryInput::ApiKey(a) = v.get(id).unwrap() else { panic!() };
        assert_eq!(a.secret, "sk-proj-abc123");
        let s = &v.search("openai")[0];
        assert_eq!((s.subtitle.as_str(), s.expires), ("platform.openai.com", day));
        assert!(v.search("platform").len() == 1);
    }

    #[test]
    fn secrets_are_never_searchable_or_in_summaries() {
        let mut v = Vault::create(&creds()).unwrap();
        v.add(codes(&["zanahoria-1"], &[])).unwrap();
        v.add(EntryInput::Note(NoteInput { title: "Caja".into(), text: "berenjena".into() })).unwrap();
        let mut key = api(None);
        if let EntryInput::ApiKey(a) = &mut key {
            a.secret = "calabacin".into();
        }
        v.add(key).unwrap();
        for word in ["zanahoria", "berenjena", "calabacin"] {
            assert!(v.search(word).is_empty(), "{word}");
        }
        let json = serde_json::to_string(&v.search("")).unwrap();
        assert!(!json.contains("zanahoria") && !json.contains("berenjena") && !json.contains("calabacin"));
    }

    #[test]
    fn favorites_survive_edits_and_reopen() {
        let mut v = Vault::create(&creds()).unwrap();
        let id = v.add(api(None)).unwrap();
        assert!(!v.search("")[0].favorite);
        v.set_favorite(id, true).unwrap();
        v.update(id, api(NaiveDate::from_ymd_opt(2030, 1, 1))).unwrap();
        let back = reopen(&v);
        assert!(back.search("")[0].favorite && back.is_favorite(id));
        let mut back = back;
        back.set_favorite(id, false).unwrap();
        assert!(!back.search("")[0].favorite);
        // Marcar como favorita no añade versiones al historial.
        let entry = back.db.entry(EntryId::from_uuid(id)).unwrap();
        assert_eq!(entry.history.as_ref().map_or(0, |h| h.get_entries().len()), 1);
    }

    #[test]
    fn kind_cannot_change_on_update() {
        let mut v = Vault::create(&creds()).unwrap();
        let id = v.add(api(None)).unwrap();
        assert!(matches!(v.update(id, codes(&["1"], &[])), Err(VaultError::Invalid(_))));
    }

    #[test]
    fn reused_passwords_are_counted() {
        let mut v = Vault::create(&creds()).unwrap();
        let login = |site: &str, pass: &str| {
            EntryInput::Login(LoginInput { site: site.into(), url: String::new(), username: String::new(), password: pass.into(), notes: String::new() })
        };
        let a = v.add(login("a", "misma")).unwrap();
        v.add(login("b", "misma")).unwrap();
        v.add(login("c", "misma")).unwrap();
        let d = v.add(login("d", "otra")).unwrap();
        let e = v.add(login("e", "")).unwrap();
        v.add(login("f", "")).unwrap();
        assert_eq!((v.password_reuse(a), v.password_reuse(d), v.password_reuse(e)), (2, 0, 0));
    }

    #[test]
    fn old_vaults_without_new_groups_get_them_on_demand() {
        let mut v = Vault::create(&creds()).unwrap();
        // Bóveda de la versión 1.0: solo Logins y Comandos.
        let ids: Vec<GroupId> = v.db.root().groups().filter(|g| g.name == CODES || g.name == NOTES).map(|g| g.id()).collect();
        for id in ids {
            v.db.group_mut(id).unwrap().remove();
        }
        let id = v.add(codes(&["1"], &[])).unwrap();
        assert_eq!(reopen(&v).search("")[0].id, id);
        assert_eq!(reopen(&v).search("")[0].kind, EntryKind::Codes);
    }

    #[test]
    fn host_of_urls() {
        assert_eq!(host("https://platform.openai.com/api-keys"), "platform.openai.com");
        assert_eq!(host("console.aws.amazon.com?x=1"), "console.aws.amazon.com");
        assert_eq!(host(""), "");
    }
}
