use std::{sync::Mutex, thread, time::{Duration, Instant}};

use tauri::{Emitter, Manager, RunEvent};

use crate::{
    clipboard,
    commands::{self, lock_now, AppState},
    core::Core,
    settings::Settings,
    winsession,
};

pub fn run() {
    let app = tauri::Builder::default()
        // Una segunda ejecución solo trae al frente la ventana abierta.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState(Mutex::new(Core::new(Settings::default_path(), Instant::now()))))
        .invoke_handler(tauri::generate_handler![
            commands::status,
            commands::create_vault,
            commands::unlock,
            commands::lock,
            commands::touch,
            commands::search,
            commands::get_entry,
            commands::add_entry,
            commands::update_entry,
            commands::delete_entry,
            commands::reload_vault,
            commands::export_vault,
            commands::copy_password,
            commands::copy_generated,
            commands::copy_username,
            commands::copy_command,
            commands::generate_password,
            commands::get_settings,
            commands::set_settings,
        ])
        .setup(|app| {
            start_timer(app.handle().clone());
            let handle = app.handle().clone();
            // Bloquear también cuando se bloquea la sesión de Windows (Win+L, suspensión).
            winsession::on_session_lock(move || {
                lock_now(&handle.state::<AppState>(), &handle, "windows");
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("no se pudo iniciar la ventana");

    app.run(|handle, event| {
        if let RunEvent::Exit = event {
            // Al cerrar, no dejar una contraseña en el portapapeles.
            if let Some(seq) = handle.state::<AppState>().with(|c| c.lock()) {
                let _ = clipboard::clear_if_unchanged(seq);
            }
        }
    });
}

fn start_timer(app: tauri::AppHandle) {
    thread::spawn(move || loop {
        thread::sleep(Duration::from_millis(500));
        let tick = app.state::<AppState>().with(|c| c.tick(Instant::now()));
        if let Some(seq) = tick.clear_clipboard {
            let _ = clipboard::clear_if_unchanged(seq);
            let _ = app.emit("clipboard-cleared", ());
        }
        if tick.locked {
            let _ = app.emit("vault-locked", "inactividad");
        }
    });
}
