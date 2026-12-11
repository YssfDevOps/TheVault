//! Une la interfaz (Slint) con el núcleo. Todo ocurre en el hilo de la ventana: sin hilos
//! de fondo ni sondeos; los únicos temporizadores existen mientras hay algo que borrar.
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
    time::{Duration, Instant, SystemTime},
};

use slint::{ComponentHandle, ModelRc, SharedString, Timer, TimerMode, VecModel, Weak};
use the_vault::{
    clipboard,
    core::Core,
    generator::{self, GeneratorOptions},
    model::{CommandInput, EntryInput, EntryKind, EntrySummary, LoginInput, VaultError},
    settings::Settings,
    view,
};
use uuid::Uuid;
use zeroize::Zeroize;

use crate::{AppWindow, CommandData, GenOptions, LoginData, Row, State};

const PLATES: usize = 6;
const TOAST_FOR: Duration = Duration::from_millis(2600);

struct Ctl {
    core: Core,
    filter: i32,
    selected: Option<Uuid>,
    editing: Option<Uuid>,
    clip_timer: Timer,
    toast_timer: Timer,
}

type Shared = Rc<RefCell<Ctl>>;

pub fn run() -> Result<(), slint::PlatformError> {
    let ui = AppWindow::new()?;
    let ctl: Shared = Rc::new(RefCell::new(Ctl {
        core: Core::new(Settings::default_path()),
        filter: 0,
        selected: None,
        editing: None,
        clip_timer: Timer::default(),
        toast_timer: Timer::default(),
    }));

    wire(&ui, &ctl);
    start(&ui, &ctl);
    ui.run()?;

    // Al cerrar, no dejar una contraseña en el portapapeles.
    if let Some(seq) = ctl.borrow_mut().core.close() {
        let _ = clipboard::clear_if_unchanged(seq);
    }
    Ok(())
}

fn start(ui: &AppWindow, ctl: &Shared) {
    let opened = ctl.borrow_mut().core.open_saved();
    let s = ui.global::<State>();
    match opened {
        Ok(()) => enter_vault(ui, ctl),
        Err(VaultError::NoVault) => s.set_screen("welcome".into()),
        Err(VaultError::MissingKey) => {
            let name = ctl.borrow().core.status().vault_path.map(|p| file_name(&p)).unwrap_or_default();
            s.set_missing_key(true);
            s.set_vault_name(name.into());
            s.set_screen("welcome".into());
        }
        Err(e) => {
            s.set_welcome_error(e.to_string().into());
            s.set_screen("welcome".into());
        }
    }
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn documents_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join("Documents")).filter(|d| d.is_dir())
}

fn kdbx_dialog() -> rfd::FileDialog {
    let d = rfd::FileDialog::new().add_filter("Bóveda KeePass", &["kdbx"]);
    match documents_dir() {
        Some(dir) => d.set_directory(dir),
        None => d,
    }
}

fn pick_key_file() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title("Elige el archivo clave de la bóveda")
        .add_filter("Archivo clave", &["keyx", "key"])
        .pick_file()
}

// ---------------------------------------------------------------- bienvenida

fn enter_vault(ui: &AppWindow, ctl: &Shared) {
    let s = ui.global::<State>();
    s.set_missing_key(false);
    s.set_welcome_error(SharedString::new());
    s.set_query(SharedString::new());
    s.set_mode("view".into());
    s.set_screen("vault".into());
    {
        let mut c = ctl.borrow_mut();
        c.filter = 0;
        c.selected = None;
    }
    s.set_filter(0);
    clear_detail(ui);
    refresh(ui, ctl);
}

fn welcome_result(ui: &AppWindow, ctl: &Shared, result: Result<(), VaultError>) {
    match result {
        Ok(()) => enter_vault(ui, ctl),
        Err(e) => ui.global::<State>().set_welcome_error(e.to_string().into()),
    }
}

// ---------------------------------------------------------------- lista y detalle

fn row_of(e: &EntrySummary) -> Row {
    let login = e.kind == EntryKind::Login;
    Row {
        id: e.id.to_string().into(),
        login,
        title: e.title.as_str().into(),
        subtitle: e.subtitle.as_str().into(),
        badge: e.interpreter.filter(|_| !login).map(view::interpreter_name).unwrap_or_default().into(),
        initial: view::initial(&e.title).into(),
        tint: view::tint_index(&e.title, PLATES) as i32,
    }
}

/// Vuelve a buscar con la consulta actual y repinta la lista y los contadores.
fn refresh(ui: &AppWindow, ctl: &Shared) {
    let s = ui.global::<State>();
    let query = s.get_query().to_string();
    let mut c = ctl.borrow_mut();
    let found = match c.core.search(&query) {
        Ok(found) => found,
        Err(e) => {
            drop(c);
            toast(ui, ctl, &e.to_string(), true);
            return;
        }
    };
    let logins = found.iter().filter(|e| e.kind == EntryKind::Login).count();
    s.set_count_logins(logins as i32);
    s.set_count_commands((found.len() - logins) as i32);
    let rows: Vec<Row> = found
        .iter()
        .filter(|e| match c.filter {
            1 => e.kind == EntryKind::Login,
            2 => e.kind == EntryKind::Command,
            _ => true,
        })
        .map(row_of)
        .collect();
    s.set_rows(ModelRc::new(VecModel::from(rows)));
    // Si la entrada elegida ya no existe (borrada fuera), se cierra su detalle.
    if let Some(id) = c.selected {
        if !found.iter().any(|e| e.id == id) {
            c.selected = None;
            drop(c);
            clear_detail(ui);
        }
    }
}

fn clear_detail(ui: &AppWindow) {
    let s = ui.global::<State>();
    s.set_selected(SharedString::new());
    s.set_has_detail(false);
    s.set_d_password(SharedString::new());
    s.set_d_revealed(false);
}

fn show_detail(ui: &AppWindow, ctl: &Shared, id: Uuid) {
    let s = ui.global::<State>();
    let entry = ctl.borrow_mut().core.get(id);
    let entry = match entry {
        Ok(entry) => entry,
        Err(e) => return toast(ui, ctl, &e.to_string(), true),
    };
    ctl.borrow_mut().selected = Some(id);
    s.set_selected(id.to_string().into());
    s.set_d_password(SharedString::new());
    s.set_d_revealed(false);
    match &entry {
        EntryInput::Login(l) => {
            s.set_detail_login(true);
            s.set_d_title(l.site.as_str().into());
            s.set_d_initial(view::initial(&l.site).into());
            s.set_d_tint(view::tint_index(&l.site, PLATES) as i32);
            s.set_d_username(l.username.as_str().into());
            s.set_d_url(l.url.as_str().into());
            s.set_d_notes(l.notes.as_str().into());
        }
        EntryInput::Command(c) => {
            s.set_detail_login(false);
            s.set_d_title(c.title.as_str().into());
            s.set_d_command(c.command.as_str().into());
            s.set_d_interpreter(view::interpreter_name(c.interpreter).into());
            let tags: Vec<SharedString> = c.tags.iter().map(|t| t.as_str().into()).collect();
            s.set_d_tags(ModelRc::new(VecModel::from(tags)));
            s.set_d_description(c.description.as_str().into());
        }
    }
    s.set_has_detail(true);
}

fn selected(ctl: &Shared) -> Option<Uuid> {
    ctl.borrow().selected
}

// ---------------------------------------------------------------- avisos y portapapeles

fn toast(ui: &AppWindow, ctl: &Shared, text: &str, error: bool) {
    let s = ui.global::<State>();
    s.set_toast(text.into());
    s.set_toast_error(error);
    s.set_toast_seconds(0);
    let weak = ui.as_weak();
    ctl.borrow().toast_timer.start(TimerMode::SingleShot, TOAST_FOR, move || {
        if let Some(ui) = weak.upgrade() {
            let s = ui.global::<State>();
            if s.get_toast_seconds() <= 0 {
                s.set_toast(SharedString::new());
            }
        }
    });
}

/// Copia un secreto, lo excluye del historial y programa su borrado.
fn copy_secret(ui: &AppWindow, ctl: &Shared, mut text: String, what: &str) {
    let copied = clipboard::copy_secret(&text);
    text.zeroize();
    let seq = match copied {
        Ok(seq) => seq,
        Err(e) => return toast(ui, ctl, &e.to_string(), true),
    };
    let secs = {
        let mut c = ctl.borrow_mut();
        c.core.password_copied(seq, Instant::now());
        c.toast_timer.stop();
        c.core.settings().clipboard_seconds
    };
    let s = ui.global::<State>();
    s.set_toast(what.into());
    s.set_toast_error(false);
    s.set_toast_total(secs.into());
    s.set_toast_seconds(secs.into());

    let (weak, shared) = (ui.as_weak(), ctl.clone());
    // Un poco de margen para que el núcleo ya lo considere vencido.
    let after = Duration::from_secs(secs.into()) + Duration::from_millis(60);
    ctl.borrow().clip_timer.start(TimerMode::SingleShot, after, move || clear_clipboard(&weak, &shared));
}

fn clear_clipboard(weak: &Weak<AppWindow>, ctl: &Shared) {
    let due = ctl.borrow_mut().core.tick(Instant::now());
    if let Some(seq) = due {
        let _ = clipboard::clear_if_unchanged(seq);
        if let Some(ui) = weak.upgrade() {
            toast(&ui, ctl, "Portapapeles borrado", false);
        }
    }
}

fn copy_plain(ui: &AppWindow, ctl: &Shared, id: Uuid, what: &str, done: &str) {
    let text = ctl.borrow_mut().core.copy_text(id, what);
    match text.and_then(|mut t| {
        let r = clipboard::copy_command(&t);
        t.zeroize();
        r
    }) {
        Ok(()) => toast(ui, ctl, done, false),
        Err(e) => toast(ui, ctl, &e.to_string(), true),
    }
}

fn copy_password(ui: &AppWindow, ctl: &Shared, id: Uuid) {
    let text = ctl.borrow_mut().core.copy_text(id, "password");
    match text {
        Ok(text) => copy_secret(ui, ctl, text, "Contraseña copiada"),
        Err(e) => toast(ui, ctl, &e.to_string(), true),
    }
}

// ---------------------------------------------------------------- formularios

fn open_form(ui: &AppWindow, ctl: &Shared, mode: &str, editing: Option<Uuid>) {
    let s = ui.global::<State>();
    ctl.borrow_mut().editing = editing;
    s.set_editing(editing.is_some());
    s.set_form_error(SharedString::new());
    s.set_form_info(SharedString::new());
    s.set_form_conflict(false);
    // Cambiar de modo vuelve a crear el formulario con los datos nuevos.
    s.set_mode("view".into());
    s.set_mode(mode.into());
}

fn save_entry(ui: &AppWindow, ctl: &Shared, input: EntryInput) {
    let s = ui.global::<State>();
    s.set_busy(true);
    let editing = ctl.borrow().editing;
    let result = {
        let mut c = ctl.borrow_mut();
        match editing {
            Some(id) => c.core.update(id, input).map(|()| id),
            None => c.core.add(input),
        }
    };
    s.set_busy(false);
    match result {
        Ok(id) => {
            s.set_mode("view".into());
            s.set_form_login(LoginData::default());
            s.set_form_command(CommandData::default());
            refresh(ui, ctl);
            show_detail(ui, ctl, id);
            toast(ui, ctl, "Guardado", false);
        }
        Err(VaultError::Conflict) => {
            s.set_form_info(SharedString::new());
            s.set_form_conflict(true);
        }
        Err(e) => {
            s.set_form_conflict(false);
            s.set_form_error(e.to_string().into());
        }
    }
}

// ---------------------------------------------------------------- generador

fn regenerate(ui: &AppWindow, opts: GenOptions) {
    let s = ui.global::<State>();
    let options = GeneratorOptions {
        length: opts.length.clamp(8, 128) as u8,
        upper: opts.upper,
        lower: opts.lower,
        digits: opts.digits,
        symbols: opts.symbols,
        exclude_similar: opts.similar,
    };
    match generator::generate(&options) {
        Ok(mut g) => {
            let (label, level) = view::strength(g.entropy_bits);
            s.set_gen_password(g.password.as_str().into());
            g.password.zeroize();
            s.set_gen_strength(label.into());
            s.set_gen_level(level);
        }
        Err(e) => {
            s.set_gen_password(SharedString::new());
            s.set_gen_strength(e.to_string().into());
            s.set_gen_level(0);
        }
    }
}

fn today() -> i64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| (d.as_secs() / 86_400) as i64)
        .unwrap_or(0)
}

// ---------------------------------------------------------------- conexiones

fn wire(ui: &AppWindow, ctl: &Shared) {
    let s = ui.global::<State>();

    // Ayuda para no repetir la captura de la ventana y el controlador en cada callback.
    macro_rules! on {
        ($setter:ident, |$ui:ident, $ctl:ident $(, $arg:ident)*| $body:block) => {{
            let weak = ui.as_weak();
            let shared = ctl.clone();
            s.$setter(move |$($arg),*| {
                let Some($ui) = weak.upgrade() else { return Default::default() };
                let $ctl = &shared;
                let $ui = &$ui;
                $body
            });
        }};
    }

    // Bienvenida
    on!(on_create_vault, |ui, ctl| {
        let name = format!("{}.kdbx", "boveda");
        let Some(path) = kdbx_dialog().set_title("Dónde guardar la bóveda").set_file_name(name).save_file() else { return };
        let r = ctl.borrow_mut().core.create_vault(&path);
        welcome_result(ui, ctl, r);
    });
    on!(on_open_vault, |ui, ctl| {
        let Some(path) = kdbx_dialog().set_title("Elige la bóveda").pick_file() else { return };
        // Primero con la clave que este PC ya guarde para esa bóveda.
        let r = ctl.borrow_mut().core.import_vault(&path, None);
        let r = match r {
            Err(VaultError::MissingKey) => {
                let Some(key) = pick_key_file() else { return };
                ctl.borrow_mut().core.import_vault(&path, Some(&key))
            }
            other => other,
        };
        welcome_result(ui, ctl, r);
    });
    on!(on_choose_key, |ui, ctl| {
        let Some(vault) = ctl.borrow().core.status().vault_path else { return };
        let Some(key) = pick_key_file() else { return };
        let r = ctl.borrow_mut().core.import_vault(&vault, Some(&key));
        welcome_result(ui, ctl, r);
    });

    // Lista
    on!(on_search, |ui, ctl, _q| { refresh(ui, ctl); });
    on!(on_set_filter, |ui, ctl, f| {
        ctl.borrow_mut().filter = f;
        ui.global::<State>().set_filter(f);
        refresh(ui, ctl);
    });
    on!(on_select, |ui, ctl, id| {
        let Ok(id) = Uuid::parse_str(&id) else { return };
        if ui.global::<State>().get_mode() != "view" {
            ui.global::<State>().set_mode("view".into());
        }
        show_detail(ui, ctl, id);
    });
    on!(on_quick_copy, |ui, ctl, row| {
        let Ok(id) = Uuid::parse_str(&row.id) else { return };
        if row.login {
            copy_password(ui, ctl, id);
        } else {
            copy_plain(ui, ctl, id, "command", "Comando copiado");
        }
    });

    // Detalle
    on!(on_reveal, |ui, ctl, show| {
        let s = ui.global::<State>();
        if !show {
            s.set_d_password(SharedString::new());
            s.set_d_revealed(false);
            return;
        }
        let Some(id) = selected(ctl) else { return };
        let text = ctl.borrow_mut().core.copy_text(id, "password");
        match text {
            Ok(mut t) => {
                s.set_d_password(t.as_str().into());
                t.zeroize();
                s.set_d_revealed(true);
            }
            Err(e) => toast(ui, ctl, &e.to_string(), true),
        }
    });
    on!(on_copy_password, |ui, ctl| {
        if let Some(id) = selected(ctl) {
            copy_password(ui, ctl, id);
        }
    });
    on!(on_copy_username, |ui, ctl| {
        if let Some(id) = selected(ctl) {
            copy_plain(ui, ctl, id, "username", "Usuario copiado");
        }
    });
    on!(on_copy_command, |ui, ctl| {
        if let Some(id) = selected(ctl) {
            copy_plain(ui, ctl, id, "command", "Comando copiado");
        }
    });

    // Formularios
    on!(on_new_login, |ui, ctl| {
        ui.global::<State>().set_form_login(LoginData::default());
        open_form(ui, ctl, "login", None);
    });
    on!(on_new_command, |ui, ctl| {
        ui.global::<State>().set_form_command(CommandData { interpreter: "PowerShell".into(), ..Default::default() });
        open_form(ui, ctl, "command", None);
    });
    on!(on_edit, |ui, ctl| {
        let Some(id) = selected(ctl) else { return };
        let entry = ctl.borrow_mut().core.get(id);
        let s = ui.global::<State>();
        match entry {
            Ok(EntryInput::Login(l)) => {
                s.set_form_login(LoginData {
                    site: l.site.as_str().into(),
                    url: l.url.as_str().into(),
                    username: l.username.as_str().into(),
                    password: l.password.as_str().into(),
                    notes: l.notes.as_str().into(),
                });
                open_form(ui, ctl, "login", Some(id));
            }
            Ok(EntryInput::Command(c)) => {
                s.set_form_command(CommandData {
                    title: c.title.as_str().into(),
                    command: c.command.as_str().into(),
                    interpreter: view::interpreter_name(c.interpreter).into(),
                    tags: c.tags.join(", ").into(),
                    description: c.description.as_str().into(),
                });
                open_form(ui, ctl, "command", Some(id));
            }
            Err(e) => toast(ui, ctl, &e.to_string(), true),
        }
    });
    on!(on_save_login, |ui, ctl, d| {
        let input = EntryInput::Login(LoginInput {
            site: d.site.to_string(),
            url: d.url.to_string(),
            username: d.username.to_string(),
            password: d.password.to_string(),
            notes: d.notes.to_string(),
        });
        save_entry(ui, ctl, input);
    });
    on!(on_save_command, |ui, ctl, d| {
        let input = EntryInput::Command(CommandInput {
            title: d.title.to_string(),
            command: d.command.to_string(),
            interpreter: view::parse_interpreter(&d.interpreter),
            tags: view::parse_tags(&d.tags),
            description: d.description.to_string(),
        });
        save_entry(ui, ctl, input);
    });
    on!(on_cancel_form, |ui, _ctl| {
        let s = ui.global::<State>();
        s.set_mode("view".into());
        s.set_form_login(LoginData::default());
    });
    on!(on_reload, |ui, ctl| {
        let r = ctl.borrow_mut().core.reload();
        let s = ui.global::<State>();
        match r {
            Ok(()) => {
                refresh(ui, ctl);
                s.set_form_conflict(false);
                s.set_form_error(SharedString::new());
                s.set_form_info("Bóveda recargada. Guarda de nuevo para aplicar tus cambios.".into());
            }
            Err(e) => s.set_form_error(e.to_string().into()),
        }
    });

    // Borrar
    on!(on_ask_delete, |ui, _ctl| { ui.global::<State>().set_confirm_delete(true); });
    on!(on_do_delete, |ui, ctl| {
        let s = ui.global::<State>();
        s.set_confirm_delete(false);
        let Some(id) = selected(ctl) else { return };
        let r = ctl.borrow_mut().core.delete(id);
        match r {
            Ok(()) => {
                ctl.borrow_mut().selected = None;
                clear_detail(ui);
                refresh(ui, ctl);
                toast(ui, ctl, "Borrado", false);
            }
            Err(e) => toast(ui, ctl, &e.to_string(), true),
        }
    });

    // Generador
    on!(on_open_generator, |ui, _ctl, for_form| {
        let s = ui.global::<State>();
        s.set_gen_for_form(for_form);
        regenerate(ui, s.get_gen_options());
        s.set_show_generator(true);
    });
    on!(on_regenerate, |ui, _ctl, opts| { regenerate(ui, opts); });
    on!(on_copy_generated, |ui, ctl| {
        let pw = ui.global::<State>().get_gen_password().to_string();
        if !pw.is_empty() {
            copy_secret(ui, ctl, pw, "Contraseña copiada");
        }
    });
    on!(on_use_generated, |ui, _ctl| {
        let s = ui.global::<State>();
        s.set_gen_applied(s.get_gen_applied() + 1);
        s.set_show_generator(false);
    });

    // Ajustes
    on!(on_open_settings, |ui, ctl| {
        let s = ui.global::<State>();
        let (settings, path) = {
            let c = ctl.borrow();
            (c.core.settings(), c.core.status().vault_path)
        };
        s.set_set_seconds(settings.clipboard_seconds.into());
        s.set_set_vault_path(path.map(|p| p.display().to_string()).unwrap_or_default().into());
        s.set_set_info(SharedString::new());
        s.set_set_error(SharedString::new());
        s.set_show_settings(true);
    });
    on!(on_save_settings, |ui, ctl, secs| {
        let s = ui.global::<State>();
        let settings = Settings { clipboard_seconds: secs.clamp(5, 120) as u16, ..ctl.borrow().core.settings() };
        let r = ctl.borrow_mut().core.set_settings(settings);
        match r {
            Ok(()) => {
                s.set_show_settings(false);
                toast(ui, ctl, "Ajustes guardados", false);
            }
            Err(e) => s.set_set_error(e.to_string().into()),
        }
    });
    on!(on_export_copy, |ui, ctl| {
        let s = ui.global::<State>();
        let vault = ctl.borrow().core.status().vault_path;
        let name = view::backup_name(vault.as_deref(), today());
        let Some(dest) = kdbx_dialog().set_title("Dónde guardar la copia").set_file_name(name).save_file() else { return };
        let r = ctl.borrow_mut().core.export(&dest);
        match r {
            Ok(b) => {
                s.set_set_error(SharedString::new());
                s.set_set_info(
                    format!("Copia guardada: {} y su clave {}. Guárdalas juntas.", file_name(&b.vault), file_name(&b.key)).into(),
                );
            }
            Err(e) => {
                s.set_set_info(SharedString::new());
                s.set_set_error(e.to_string().into());
            }
        }
    });
}
