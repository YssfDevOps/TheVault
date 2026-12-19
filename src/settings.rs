//! Ajustes no sensibles en `%LOCALAPPDATA%\TheVault\settings.json`.
//! Nunca se guarda aquí la ruta del archivo clave ni nada de la bóveda.
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{generator::GeneratorOptions, model::VaultError};

/// Apariencia: seguir a Windows o fijar una.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub vault_path: Option<PathBuf>,
    pub clipboard_seconds: u16,
    pub theme: Theme,
    /// Últimas opciones del generador, para no tener que elegirlas cada vez.
    pub generator: GeneratorOptions,
    /// Acceso directo en el menú Inicio (y así en la búsqueda de Windows).
    pub start_menu: bool,
}

/// Segundos que un secreto copiado se queda en el portapapeles, si no se cambia.
pub const CLIPBOARD_DEFAULT: u16 = 60;
/// El valor por defecto hasta la 2.0: se pasa al nuevo, porque se quedaba corto.
const CLIPBOARD_OLD_DEFAULT: u16 = 20;

impl Default for Settings {
    fn default() -> Self {
        Self {
            vault_path: None,
            clipboard_seconds: CLIPBOARD_DEFAULT,
            theme: Theme::System,
            generator: GeneratorOptions::default(),
            start_menu: true,
        }
    }
}

impl Settings {
    /// Ruta estándar de los ajustes. Trae los datos de la carpeta del nombre anterior.
    pub fn default_path() -> PathBuf {
        let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        let dir = base.join("TheVault");
        migrate(&base.join("local-vault"), &dir);
        dir.join("settings.json")
    }

    /// Nunca falla: un archivo ausente, dañado o fuera de rango da los valores por defecto.
    pub fn load(path: &Path) -> Settings {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
            .filter(|s| s.validate().is_ok())
            .map(|mut s| {
                if s.clipboard_seconds == CLIPBOARD_OLD_DEFAULT {
                    s.clipboard_seconds = CLIPBOARD_DEFAULT;
                }
                s
            })
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), VaultError> {
        self.validate()?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| VaultError::Io(e.to_string()))?;
        crate::storage::write_atomically(path, json.as_bytes(), false)?;
        Ok(())
    }

    /// Comprueba los rangos: portapapeles de 5 s a 5 min.
    pub fn validate(&self) -> Result<(), VaultError> {
        if !(5..=300).contains(&self.clipboard_seconds) {
            return Err(VaultError::Invalid(
                "El borrado del portapapeles debe estar entre 5 segundos y 5 minutos".into(),
            ));
        }
        Ok(())
    }
}

/// Copia ajustes y claves de la carpeta antigua si la nueva aún no existe.
/// Copiar (no mover): si algo falla a medias, la carpeta antigua sigue intacta.
pub fn migrate(old: &Path, new: &Path) {
    if new.exists() || !old.join("settings.json").is_file() {
        return;
    }
    let tmp = new.with_extension("migrando");
    let copied = (|| -> std::io::Result<()> {
        std::fs::create_dir_all(&tmp)?;
        for entry in std::fs::read_dir(old)? {
            let path = entry?.path();
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            if name == "settings.json" || (name.starts_with("clave-") && name.ends_with(".dpapi")) {
                std::fs::copy(&path, tmp.join(name))?;
            }
        }
        std::fs::rename(&tmp, new)
    })();
    if copied.is_err() {
        let _ = std::fs::remove_dir_all(&tmp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrate_copies_settings_and_keys_once() {
        let dir = tempfile::tempdir().unwrap();
        let (old, new) = (dir.path().join("local-vault"), dir.path().join("TheVault"));
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("settings.json"), "{}").unwrap();
        std::fs::write(old.join("clave-ab.dpapi"), "k").unwrap();
        std::fs::write(old.join("local-vault.exe"), "exe").unwrap();
        migrate(&old, &new);
        assert_eq!(std::fs::read_to_string(new.join("clave-ab.dpapi")).unwrap(), "k");
        assert!(new.join("settings.json").is_file());
        assert!(!new.join("local-vault.exe").exists());
        assert!(old.join("clave-ab.dpapi").is_file());
        // Una segunda vez no pisa nada.
        std::fs::write(new.join("settings.json"), "nuevo").unwrap();
        migrate(&old, &new);
        assert_eq!(std::fs::read_to_string(new.join("settings.json")).unwrap(), "nuevo");
    }

    #[test]
    fn migrate_without_old_data_does_nothing() {
        let dir = tempfile::tempdir().unwrap();
        migrate(&dir.path().join("no-existe"), &dir.path().join("TheVault"));
        assert!(!dir.path().join("TheVault").exists());
    }

    #[test]
    fn missing_file_gives_defaults() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(Settings::load(&dir.path().join("settings.json")), Settings::default());
    }

    #[test]
    fn save_then_load() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub").join("settings.json");
        let s = Settings {
            vault_path: Some(r"D:\Bóveda\mía.kdbx".into()),
            clipboard_seconds: 45,
            theme: Theme::Dark,
            generator: GeneratorOptions { words: 6, separator: '.', ..Default::default() },
            start_menu: false,
        };
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path), s);
    }

    #[test]
    fn corrupt_settings_fall_back_to_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, "{ esto no es json").unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
        // Valores fuera de rango, p. ej. editados a mano, vuelven al valor por defecto.
        std::fs::write(&path, r#"{"vaultPath":null,"clipboardSeconds":9999}"#).unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
    }

    #[test]
    fn validate_checks_ranges() {
        let ok = Settings::default();
        assert!(ok.validate().is_ok());
        for bad in [
            Settings { clipboard_seconds: 4, ..Settings::default() },
            Settings { clipboard_seconds: 301, ..Settings::default() },
        ] {
            assert!(matches!(bad.validate(), Err(VaultError::Invalid(_))), "{bad:?}");
        }
    }

    #[test]
    fn settings_from_version_1_keep_their_values() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, r#"{"vaultPath":"C:\\v.kdbx","clipboardSeconds":30}"#).unwrap();
        let s = Settings::load(&path);
        assert_eq!((s.clipboard_seconds, s.theme), (30, Theme::System));
        assert_eq!(s.vault_path, Some(PathBuf::from(r"C:\v.kdbx")));
    }

    #[test]
    fn old_default_of_20_seconds_becomes_one_minute() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        assert_eq!(Settings::default().clipboard_seconds, 60);
        std::fs::write(&path, r#"{"clipboardSeconds":20}"#).unwrap();
        assert_eq!(Settings::load(&path).clipboard_seconds, 60);
        std::fs::write(&path, r#"{"clipboardSeconds":300}"#).unwrap();
        assert_eq!(Settings::load(&path).clipboard_seconds, 300);
    }

    #[test]
    fn settings_json_has_no_secrets() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        Settings::default().save(&path).unwrap();
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let mut keys: Vec<_> = v.as_object().unwrap().keys().cloned().collect();
        keys.sort();
        assert_eq!(keys, ["clipboardSeconds", "generator", "startMenu", "theme", "vaultPath"]);
    }
}
