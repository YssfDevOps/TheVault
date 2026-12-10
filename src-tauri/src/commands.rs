//! Comandos que puede llamar la interfaz. Solo traducen: la lógica está en `core`.
use std::{path::PathBuf, sync::Mutex, time::Instant};

use tauri::State;
use uuid::Uuid;
use zeroize::Zeroize;

use crate::{
    clipboard,
    core::{Backup, Core, Status},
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
}

/// Estado actual. Si la bóveda no está abierta, intenta abrirla con la clave guardada.
/// Devuelve también por qué no se pudo (sin bóveda, sin clave, archivo dañado...).
#[tauri::command]
pub fn status(state: State<'_, AppState>) -> Startup {
    state.with(|c| {
        let problem = if c.status().open { None } else { c.open_saved().err() };
        Startup { status: c.status(), problem }
    })
}

#[derive(serde::Serialize)]
pub struct Startup {
    #[serde(flatten)]
    status: Status,
    problem: Option<VaultError>,
}

#[tauri::command]
pub fn create_vault(state: State<'_, AppState>, path: PathBuf) -> Res<()> {
    state.with(|c| c.create_vault(&path))
}

#[tauri::command]
pub fn import_vault(state: State<'_, AppState>, path: PathBuf, key_file: Option<PathBuf>) -> Res<()> {
    state.with(|c| c.import_vault(&path, key_file.as_deref()))
}

#[tauri::command]
pub fn search(state: State<'_, AppState>, query: String) -> Res<Vec<EntrySummary>> {
    state.with(|c| c.search(&query))
}

#[tauri::command]
pub fn get_entry(state: State<'_, AppState>, id: Uuid) -> Res<EntryInput> {
    state.with(|c| c.get(id))
}

#[tauri::command]
pub fn add_entry(state: State<'_, AppState>, input: EntryInput) -> Res<Uuid> {
    state.with(|c| c.add(input))
}

#[tauri::command]
pub fn update_entry(state: State<'_, AppState>, id: Uuid, input: EntryInput) -> Res<()> {
    state.with(|c| c.update(id, input))
}

#[tauri::command]
pub fn delete_entry(state: State<'_, AppState>, id: Uuid) -> Res<()> {
    state.with(|c| c.delete(id))
}

#[tauri::command]
pub fn reload_vault(state: State<'_, AppState>) -> Res<()> {
    state.with(|c| c.reload())
}

#[tauri::command]
pub fn export_vault(state: State<'_, AppState>, dest: PathBuf) -> Res<Backup> {
    state.with(|c| c.export(&dest))
}

/// Copia la contraseña, que se borrará sola. Devuelve los segundos hasta el borrado.
#[tauri::command]
pub fn copy_password(state: State<'_, AppState>, id: Uuid) -> Res<u16> {
    state.with(|c| {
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
    state.with(|c| {
        c.password_copied(copied?, Instant::now());
        Ok(c.settings().clipboard_seconds)
    })
}

#[tauri::command]
pub fn copy_username(state: State<'_, AppState>, id: Uuid) -> Res<()> {
    let text = state.with(|c| c.copy_text(id, "username"))?;
    clipboard::copy_command(&text)
}

#[tauri::command]
pub fn copy_command(state: State<'_, AppState>, id: Uuid) -> Res<()> {
    let mut text = state.with(|c| c.copy_text(id, "command"))?;
    let result = clipboard::copy_command(&text);
    text.zeroize();
    result
}

#[tauri::command]
pub fn generate_password(state: State<'_, AppState>, options: GeneratorOptions) -> Res<Generated> {
    state.with(|_| generator::generate(&options))
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state.with(|c| c.settings())
}

#[tauri::command]
pub fn set_settings(state: State<'_, AppState>, settings: Settings) -> Res<()> {
    state.with(|c| c.set_settings(settings))
}
