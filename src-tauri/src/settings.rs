//! Ajustes no sensibles en `%LOCALAPPDATA%\local-vault\settings.json`.
//! Nunca se guarda aquí la ruta del archivo clave ni nada de la bóveda.
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::VaultError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub vault_path: Option<PathBuf>,
    pub lock_minutes: u8,
    pub clipboard_seconds: u16,
}

impl Default for Settings {
    fn default() -> Self {
        Self { vault_path: None, lock_minutes: 5, clipboard_seconds: 20 }
    }
}

impl Settings {
    /// Ruta estándar de los ajustes.
    pub fn default_path() -> PathBuf {
        let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        base.join("local-vault").join("settings.json")
    }

    /// Nunca falla: un archivo ausente, dañado o fuera de rango da los valores por defecto.
    pub fn load(path: &Path) -> Settings {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
            .filter(|s| s.validate().is_ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), VaultError> {
        self.validate()?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| VaultError::Io(e.to_string()))?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    /// Comprueba los rangos: bloqueo de 1 a 60 min, portapapeles de 5 a 120 s.
    pub fn validate(&self) -> Result<(), VaultError> {
        if !(1..=60).contains(&self.lock_minutes) {
            return Err(VaultError::Invalid("El bloqueo debe estar entre 1 y 60 minutos".into()));
        }
        if !(5..=120).contains(&self.clipboard_seconds) {
            return Err(VaultError::Invalid(
                "El borrado del portapapeles debe estar entre 5 y 120 segundos".into(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_gives_defaults() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(Settings::load(&dir.path().join("settings.json")), Settings::default());
    }

    #[test]
    fn save_then_load() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sub").join("settings.json");
        let s = Settings { vault_path: Some(r"D:\Bóveda\mía.kdbx".into()), lock_minutes: 15, clipboard_seconds: 45 };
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
        std::fs::write(&path, r#"{"vaultPath":null,"lockMinutes":0,"clipboardSeconds":9999}"#).unwrap();
        assert_eq!(Settings::load(&path), Settings::default());
    }

    #[test]
    fn validate_checks_ranges() {
        let ok = Settings::default();
        assert!(ok.validate().is_ok());
        for bad in [
            Settings { lock_minutes: 0, ..Settings::default() },
            Settings { lock_minutes: 61, ..Settings::default() },
            Settings { clipboard_seconds: 4, ..Settings::default() },
            Settings { clipboard_seconds: 121, ..Settings::default() },
        ] {
            assert!(matches!(bad.validate(), Err(VaultError::Invalid(_))), "{bad:?}");
        }
    }

    #[test]
    fn settings_json_has_only_three_keys() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        Settings::default().save(&path).unwrap();
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let mut keys: Vec<_> = v.as_object().unwrap().keys().cloned().collect();
        keys.sort();
        assert_eq!(keys, ["clipboardSeconds", "lockMinutes", "vaultPath"]);
    }
}
