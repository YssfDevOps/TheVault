//! Crea una bóveda de prueba con entradas de ejemplo en `%LOCALAPPDATA%`
//! (úsese con LOCALAPPDATA apuntando a una carpeta temporal).
use the_vault::{
    core::Core,
    model::{CommandInput, EntryInput, Interpreter, LoginInput},
    settings::Settings,
};

fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("carpeta"));
    let mut core = Core::new(Settings::default_path());
    core.create_vault(&dir.join("prueba.kdbx")).unwrap();
    for i in 0..40 {
        core.add(EntryInput::Login(LoginInput {
            site: format!("sitio{i}.com"),
            url: format!("https://sitio{i}.com"),
            username: format!("usuario{i}"),
            password: format!("Clave-{i}-xyz"),
            notes: String::new(),
        }))
        .unwrap();
    }
    for i in 0..15 {
        core.add(EntryInput::Command(CommandInput {
            title: format!("Comando {i}"),
            command: format!("Get-Process -Id {i}"),
            interpreter: Interpreter::PowerShell,
            tags: vec!["prueba".into()],
            description: String::new(),
        }))
        .unwrap();
    }
    println!("ok");
}
