//! Compatibilidad real con KeePassXC. Necesita `keepassxc-cli` (variable KEEPASSXC_CLI
//! o la ruta de instalación por defecto).
use std::{
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use local_vault_lib::{model::Credentials, vault::Vault};

const PASSWORD: &str = "una clave maestra larga";

fn cli(args: &[&str], file: &Path, rest: &[&str]) -> (bool, String) {
    let exe = std::env::var_os("KEEPASSXC_CLI")
        .map(PathBuf::from)
        .unwrap_or_else(|| r"C:\Program Files\KeePassXC\keepassxc-cli.exe".into());
    let mut child = Command::new(exe)
        .args(args)
        .arg(file)
        .args(rest)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("keepassxc-cli no está instalado");
    writeln!(child.stdin.take().unwrap(), "{PASSWORD}").unwrap();
    let out = child.wait_with_output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    if !out.status.success() {
        eprintln!("{}", String::from_utf8_lossy(&out.stderr));
    }
    (out.status.success(), text)
}

#[test]
fn keepassxc_opens_our_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v.kdbx");
    let creds = Credentials::new(PASSWORD.into(), None).unwrap();
    std::fs::write(&path, Vault::create(&creds).unwrap().to_bytes(&creds).unwrap()).unwrap();

    let (ok, out) = cli(&["ls", "-q"], &path, &[]);
    assert!(ok);
    assert!(out.contains("Logins/") && out.contains("Comandos/"), "{out}");
}

#[test]
fn keepassxc_reads_our_entries() {
    use local_vault_lib::model::{EntryInput, LoginInput};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v.kdbx");
    let creds = Credentials::new(PASSWORD.into(), None).unwrap();
    let mut vault = Vault::create(&creds).unwrap();
    vault
        .add(EntryInput::Login(LoginInput {
            site: "github.com".into(),
            url: "https://github.com".into(),
            username: "yo@correo.es".into(),
            password: "pa$$wörd-ñ".into(),
            notes: String::new(),
        }))
        .unwrap();
    std::fs::write(&path, vault.to_bytes(&creds).unwrap()).unwrap();

    let (ok, out) = cli(&["show", "-q", "-s", "-a", "Password"], &path, &["Logins/github.com"]);
    assert!(ok);
    assert_eq!(out.trim(), "pa$$wörd-ñ");
    let (ok, out) = cli(&["show", "-q", "-a", "UserName"], &path, &["Logins/github.com"]);
    assert!(ok);
    assert_eq!(out.trim(), "yo@correo.es");
}

#[test]
fn keepassxc_opens_with_exported_key_file_only() {
    use secrecy::ExposeSecret;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v.kdbx");
    let key_path = dir.path().join("v.keyx");
    let key = local_vault_lib::keyfile::generate().unwrap();
    std::fs::write(&key_path, key.expose_secret()).unwrap();
    let creds = Credentials::from_key(key);
    std::fs::write(&path, Vault::create(&creds).unwrap().to_bytes(&creds).unwrap()).unwrap();

    let exe = std::env::var_os("KEEPASSXC_CLI")
        .map(PathBuf::from)
        .unwrap_or_else(|| r"C:\Program Files\KeePassXC\keepassxc-cli.exe".into());
    let out = Command::new(exe)
        .args(["ls", "-q", "--no-password", "-k"])
        .arg(&key_path)
        .arg(&path)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(String::from_utf8_lossy(&out.stdout).contains("Comandos/"));
}
