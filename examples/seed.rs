//! Crea una bóveda de prueba con entradas de todos los tipos en `%LOCALAPPDATA%`
//! (úsese con LOCALAPPDATA apuntando a una carpeta temporal):
//! `cargo run --example seed -- <carpeta>`
use the_vault::{
    core::Core,
    model::{ApiKeyInput, CodesInput, CommandInput, EntryInput, Interpreter, LoginInput, NoteInput},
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
    for i in 0..5 {
        core.add(EntryInput::Codes(CodesInput {
            title: format!("Servicio {i}"),
            account: format!("cuenta{i}@correo.es"),
            codes: (0..10).map(|n| format!("{:04} {:04}", 1000 + n * 7 + i, 9000 - n * 13)).collect(),
            used: Vec::new(),
            notes: String::new(),
        }))
        .unwrap();
        core.add(EntryInput::ApiKey(ApiKeyInput {
            title: format!("API {i}"),
            key_id: String::new(),
            secret: format!("sk-prueba-{i}-0123456789abcdef"),
            url: "https://example.com/keys".into(),
            expires: None,
            notes: String::new(),
        }))
        .unwrap();
        core.add(EntryInput::Note(NoteInput { title: format!("Nota {i}"), text: "texto secreto".into() })).unwrap();
    }
    println!("ok");
}
