// Sin consola en la versión final.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

slint::include_modules!();

mod app;

use windows::{
    core::w,
    Win32::{
        Foundation::{GetLastError, ERROR_ALREADY_EXISTS},
        System::Threading::CreateMutexW,
        UI::WindowsAndMessaging::{FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE},
    },
};

/// Si The Vault ya está abierta, la trae al frente y devuelve `false`.
fn first_instance() -> bool {
    // El mutex vive hasta que termina el proceso.
    let _mutex = unsafe { CreateMutexW(None, true, w!("Local\\TheVault.instancia")) };
    if unsafe { GetLastError() } != ERROR_ALREADY_EXISTS {
        std::mem::forget(_mutex);
        return true;
    }
    if let Ok(hwnd) = unsafe { FindWindowW(None, w!("The Vault")) } {
        unsafe {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
        }
    }
    false
}

fn main() {
    if !first_instance() {
        return;
    }
    if let Err(e) = app::run() {
        eprintln!("The Vault no pudo abrir la ventana: {e}");
    }
}
