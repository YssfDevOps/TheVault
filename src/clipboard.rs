//! Portapapeles de Windows con los formatos que piden a Windows no guardar ni sincronizar
//! el contenido: <https://learn.microsoft.com/windows/win32/dataxchg/clipboard-formats#cloud-clipboard-and-clipboard-history-formats>
use crate::{
    clipboard_impl::{sequence, Open, CLOUD, EXCLUDE_MONITOR, HISTORY},
    model::VaultError,
};

/// Copia una contraseña: fuera del historial, de la nube y de los monitores del portapapeles.
/// Devuelve el número de secuencia para borrarla después solo si sigue ahí.
pub fn copy_secret(text: &str) -> Result<u32, VaultError> {
    {
        let clip = Open::new()?;
        clip.empty()?;
        let written = clip
            .set_text(text)
            .and_then(|()| clip.set_dword(HISTORY, 0))
            .and_then(|()| clip.set_dword(CLOUD, 0))
            .and_then(|()| clip.set_dword(EXCLUDE_MONITOR, 0));
        if let Err(e) = written {
            // Nunca dejar la contraseña sin las marcas que la excluyen del historial.
            clip.wipe_text();
            let _ = clip.empty();
            return Err(e);
        }
    }
    Ok(sequence())
}

/// Copia un comando: queda en el historial local, pero no se sube a la nube.
pub fn copy_command(text: &str) -> Result<(), VaultError> {
    let clip = Open::new()?;
    clip.empty()?;
    clip.set_text(text)?;
    clip.set_dword(CLOUD, 0)
}

/// Borra el portapapeles solo si sigue conteniendo lo que copiamos con `copy_secret`.
pub fn clear_if_unchanged(seq: u32) -> Result<bool, VaultError> {
    if sequence() != seq {
        return Ok(false);
    }
    let clip = Open::new()?;
    if sequence() != seq {
        return Ok(false);
    }
    clip.wipe_text();
    clip.empty()?;
    Ok(true)
}

#[cfg(test)]
fn read_text() -> Option<String> {
    Open::new().ok()?.text()
}

#[cfg(test)]
fn has_format(name: &str) -> bool {
    Open::new().is_ok_and(|c| c.has(crate::clipboard_impl::format_id(name)))
}

#[cfg(test)]
fn read_dword(name: &str) -> Option<u32> {
    let clip = Open::new().ok()?;
    clip.with_bytes(crate::clipboard_impl::format_id(name), |b| {
        u32::from_le_bytes([b[0], b[1], b[2], b[3]])
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::Mutex;

    /// El portapapeles es global: estas pruebas no pueden ir en paralelo.
    pub(crate) static CLIPBOARD: Mutex<()> = Mutex::new(());

    #[test]
    fn secret_sets_exclusion_formats() {
        let _g = CLIPBOARD.lock().unwrap_or_else(|e| e.into_inner());
        copy_secret("clave-ñ-123").unwrap();
        assert_eq!(read_text().as_deref(), Some("clave-ñ-123"));
        assert_eq!(read_dword(HISTORY), Some(0));
        assert_eq!(read_dword(CLOUD), Some(0));
        assert!(has_format(EXCLUDE_MONITOR));
    }

    #[test]
    fn command_blocks_cloud_only() {
        let _g = CLIPBOARD.lock().unwrap_or_else(|e| e.into_inner());
        copy_command("Get-Process | Sort-Object CPU").unwrap();
        assert_eq!(read_text().as_deref(), Some("Get-Process | Sort-Object CPU"));
        assert_eq!(read_dword(CLOUD), Some(0));
        assert!(!has_format(HISTORY));
        assert!(!has_format(EXCLUDE_MONITOR));
    }

    #[test]
    fn clears_own_secret() {
        let _g = CLIPBOARD.lock().unwrap_or_else(|e| e.into_inner());
        let seq = copy_secret("borrame").unwrap();
        assert!(clear_if_unchanged(seq).unwrap());
        assert_eq!(read_text(), None);
    }

    #[test]
    fn does_not_clear_newer_content() {
        let _g = CLIPBOARD.lock().unwrap_or_else(|e| e.into_inner());
        let seq = copy_secret("vieja").unwrap();
        copy_command("lo que copió el usuario").unwrap();
        assert!(!clear_if_unchanged(seq).unwrap());
        assert_eq!(read_text().as_deref(), Some("lo que copió el usuario"));
    }
}
