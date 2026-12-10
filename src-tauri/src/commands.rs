//! Comandos que puede llamar la interfaz. Solo traducen: la lógica está en `core`.
use std::{path::PathBuf, sync::Mutex, time::Instant};

use secrecy::SecretString;
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;
use zeroize::Zeroize;

use crate::{
    clipboard,
    core::{Core, Status},
    generator::{self, Generated, GeneratorOptions},
    model::{EntryInput, EntrySummary, VaultError},
    settings::Settings,
};

pub struct AppState(pub Mutex<Core>);

type Res<T> = Result<T, VaultError>;

impl AppState {
    pub fn with<T>(&self, f: impl FnOnce(&mut Core) -> T) -> T {
        let mut core = self.0.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut core)
    }

    /// Acción del usuario: cuenta como actividad.
    fn act<T>(&self, f: impl FnOnce(&mut Core) -> T) -> T {
        self.with(|core| {
            core.touch(Instant::now());
            f(core)
        })
    }
}

/// Bloquea y borra del portapapeles una contraseña pendiente.
pub fn lock_now(state: &AppState, app: &AppHandle, reason: &str) {
    let pending = state.with(|c| {
        let was_unlocked = c.status().unlocked;
        (c.lock(), was_unlocked)
    });
    if let Some(seq) = pending.0 {
        let _ = clipboard::clear_if_unchanged(seq);
    }
    if pending.1 {
        let _ = app.emit("vault-locked", reason);
    }
}

#[tauri::command]
pub fn status(state: State<'_, AppState>) -> Status {
    state.with(|c| c.status())
}

#[tauri::command]
pub fn create_vault(
    state: State<'_, AppState>,
    path: PathBuf,
    password: String,
    key_file: Option<PathBuf>,
) -> Res<()> {
    let password = SecretString::from(password);
    state.act(|c| c.create_vault(&path, password, key_file.as_deref(), Instant::now()))
}

#[tauri::command]
pub fn unlock(
    state: State<'_, AppState>,
    path: PathBuf,
    password: String,
    key_file: Option<PathBuf>,
) -> Res<()> {
    let password = SecretString::from(password);
    state.act(|c| c.unlock(&path, password, key_file.as_deref(), Instant::now()))
}

#[tauri::command]
pub fn lock(state: State<'_, AppState>, app: AppHandle) {
    lock_now(&state, &app, "manual");
}

#[tauri::command]
pub fn touch(state: State<'_, AppState>) {
    state.with(|c| c.touch(Instant::now()));
}

#[tauri::command]
pub fn search(state: State<'_, AppState>, query: String) -> Res<Vec<EntrySummary>> {
    state.act(|c| c.search(&query))
}

#[tauri::command]
pub fn get_entry(state: State<'_, AppState>, id: Uuid) -> Res<EntryInput> {
    state.act(|c| c.get(id))
}

#[tauri::command]
pub fn add_entry(state: State<'_, AppState>, input: EntryInput) -> Res<Uuid> {
    state.act(|c| c.add(input))
}

#[tauri::command]
pub fn update_entry(state: State<'_, AppState>, id: Uuid, input: EntryInput) -> Res<()> {
    state.act(|c| c.update(id, input))
}

#[tauri::command]
pub fn delete_entry(state: State<'_, AppState>, id: Uuid) -> Res<()> {
    state.act(|c| c.delete(id))
}

#[tauri::command]
pub fn reload_vault(state: State<'_, AppState>) -> Res<()> {
    state.act(|c| c.reload())
}

#[tauri::command]
pub fn export_vault(state: State<'_, AppState>, dest: PathBuf) -> Res<()> {
    state.act(|c| c.export(&dest))
}

/// Copia la contraseña, que se borrará sola. Devuelve los segundos hasta el borrado.
#[tauri::command]
pub fn copy_password(state: State<'_, AppState>, id: Uuid) -> Res<u16> {
    state.act(|c| {
        let mut text = c.copy_text(id, "password")?;
        let copied = clipboard::copy_secret(&text);
        text.zeroize();
        c.password_copied(copied?, Instant::now());
        Ok(c.settings().clipboard_seconds)
    })
}

/// Copia una contraseña recién generada, con el mismo borrado automático.
#[tauri::command]
pub fn copy_generated(state: State<'_, AppState>, mut password: String) -> Res<u16> {
    let copied = clipboard::copy_secret(&password);
    password.zeroize();
    state.act(|c| {
        c.password_copied(copied?, Instant::now());
        Ok(c.settings().clipboard_seconds)
    })
}

#[tauri::command]
pub fn copy_username(state: State<'_, AppState>, id: Uuid) -> Res<()> {
    let text = state.act(|c| c.copy_text(id, "username"))?;
    clipboard::copy_command(&text)
}

#[tauri::command]
pub fn copy_command(state: State<'_, AppState>, id: Uuid) -> Res<()> {
    let mut text = state.act(|c| c.copy_text(id, "command"))?;
    let result = clipboard::copy_command(&text);
    text.zeroize();
    result
}

#[tauri::command]
pub fn generate_password(state: State<'_, AppState>, options: GeneratorOptions) -> Res<Generated> {
    state.act(|_| generator::generate(&options))
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state.with(|c| c.settings())
}

#[tauri::command]
pub fn set_settings(state: State<'_, AppState>, settings: Settings) -> Res<()> {
    state.act(|c| c.set_settings(settings))
}
