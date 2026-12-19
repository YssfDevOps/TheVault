//! Acceso directo en el menú Inicio, para que The Vault aparezca en la búsqueda de Windows.
//! El `.exe` es portátil: no hay instalador que lo cree, así que lo crea la propia app y lo
//! corrige si el `.exe` cambia de sitio.
use std::path::{Path, PathBuf};

use windows::{
    core::{Interface, HSTRING},
    Win32::{
        Storage::FileSystem::WIN32_FIND_DATAW,
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
            COINIT_APARTMENTTHREADED, STGM_READ,
        },
        UI::Shell::{FOLDERID_Programs, IShellLinkW, SHGetKnownFolderPath, ShellLink, KF_FLAG_DEFAULT},
    },
};

use crate::model::VaultError;

/// Nombre del acceso directo: es lo que se ve en Inicio y lo que encuentra la búsqueda.
pub const NAME: &str = "The Vault.lnk";

/// Carpeta de programas del menú Inicio del usuario
/// (`%APPDATA%\Microsoft\Windows\Start Menu\Programs`).
pub fn programs_dir() -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Programs, KF_FLAG_DEFAULT, None).ok()?;
        let path = p.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(p.0 as *const _));
        path
    }
}

/// ¿Es un `.exe` recién compilado con cargo (`target\debug` o `target\release`)? Esos no
/// se anclan al menú Inicio: cambian con cada compilación.
pub fn is_dev_build(exe: &Path) -> bool {
    let mut parts = exe.parent().into_iter().flat_map(|p| p.iter().rev().take(2));
    let build = parts.next().and_then(|s| s.to_str()).unwrap_or_default().to_ascii_lowercase();
    let target = parts.next().and_then(|s| s.to_str()).unwrap_or_default().to_ascii_lowercase();
    // También .../target/debug/examples o .../target/<triple>/release.
    let deep = exe.iter().any(|c| c.eq_ignore_ascii_case("target"))
        && exe.iter().any(|c| c.eq_ignore_ascii_case("debug") || c.eq_ignore_ascii_case("release"));
    (target == "target" && (build == "debug" || build == "release")) || deep
}

/// COM para este hilo mientras dura el valor.
struct Com(bool);

impl Com {
    fn init() -> Com {
        // S_OK o S_FALSE hay que equilibrarlos; si el hilo ya tenía otro modelo, COM ya
        // está disponible y no se toca.
        Com(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

fn err(e: windows::core::Error) -> VaultError {
    VaultError::Io(format!("No se pudo crear el acceso directo del menú Inicio: {}", e.message()))
}

/// Adónde apunta un acceso directo, si se puede leer.
pub fn target(link: &Path) -> Option<PathBuf> {
    let _com = Com::init();
    unsafe {
        let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let file: IPersistFile = shell.cast().ok()?;
        file.Load(&HSTRING::from(link.as_os_str()), STGM_READ).ok()?;
        let mut buf = [0u16; 1024];
        let mut data = WIN32_FIND_DATAW::default();
        shell.GetPath(&mut buf, &mut data, 0).ok()?;
        let len = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
        Some(PathBuf::from(String::from_utf16_lossy(&buf[..len])))
    }
}

/// Crea o corrige el acceso directo en `dir` para que abra `exe`. Devuelve `true` si ha
/// escrito algo (no hace nada si ya apunta bien).
pub fn ensure(dir: &Path, exe: &Path) -> Result<bool, VaultError> {
    let link = dir.join(NAME);
    if link.is_file() && target(&link).is_some_and(|t| same_path(&t, exe)) {
        return Ok(false);
    }
    std::fs::create_dir_all(dir)?;
    let _com = Com::init();
    unsafe {
        let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(err)?;
        shell.SetPath(&HSTRING::from(exe.as_os_str())).map_err(err)?;
        if let Some(parent) = exe.parent() {
            shell.SetWorkingDirectory(&HSTRING::from(parent.as_os_str())).map_err(err)?;
        }
        shell
            .SetDescription(&HSTRING::from("Contraseñas, códigos de respaldo, claves API, comandos y notas"))
            .map_err(err)?;
        shell.SetIconLocation(&HSTRING::from(exe.as_os_str()), 0).map_err(err)?;
        let file: IPersistFile = shell.cast().map_err(err)?;
        file.Save(&HSTRING::from(link.as_os_str()), true).map_err(err)?;
    }
    Ok(true)
}

/// Quita el acceso directo, si existe.
pub fn remove(dir: &Path) -> Result<(), VaultError> {
    match std::fs::remove_file(dir.join(NAME)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

/// Misma ruta aunque una venga en forma corta (`RUNNER~1`) y otra en larga, o con otras
/// mayúsculas.
fn same_path(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        let p = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        p.to_string_lossy().replace('/', "\\").to_lowercase()
    };
    norm(a) == norm(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_fixes_and_removes_the_shortcut() {
        let dir = tempfile::tempdir().unwrap();
        let exe = std::env::current_exe().unwrap();
        assert!(ensure(dir.path(), &exe).unwrap(), "lo crea");
        let link = dir.path().join(NAME);
        assert!(same_path(&target(&link).unwrap(), &exe));
        assert!(!ensure(dir.path(), &exe).unwrap(), "si ya apunta bien no lo toca");

        // El .exe se ha movido: lo corrige.
        let other = dir.path().join("Otra carpeta").join("TheVault.exe");
        std::fs::create_dir_all(other.parent().unwrap()).unwrap();
        std::fs::copy(&exe, &other).unwrap();
        assert!(ensure(dir.path(), &other).unwrap());
        assert!(same_path(&target(&link).unwrap(), &other));

        remove(dir.path()).unwrap();
        assert!(!link.exists());
        remove(dir.path()).unwrap(); // dos veces no es un error
    }

    #[test]
    fn dev_builds_are_not_pinned() {
        assert!(is_dev_build(Path::new(r"C:\code\TheVault\target\release\TheVault.exe")));
        assert!(is_dev_build(Path::new(r"C:\code\TheVault\target\debug\TheVault.exe")));
        assert!(is_dev_build(Path::new(r"C:\code\TheVault\target\debug\examples\e2e.exe")));
        assert!(!is_dev_build(Path::new(r"C:\Users\yo\AppData\Local\Programs\TheVault\TheVault.exe")));
        assert!(!is_dev_build(Path::new(r"D:\Apps\TheVault.exe")));
    }

    #[test]
    fn programs_dir_is_the_start_menu() {
        let dir = programs_dir().unwrap();
        assert!(dir.ends_with(r"Microsoft\Windows\Start Menu\Programs"), "{dir:?}");
    }
}
