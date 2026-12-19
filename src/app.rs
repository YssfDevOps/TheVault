//! Une la interfaz (Slint) con el núcleo. Todo ocurre en el hilo de la ventana: sin hilos
//! de fondo ni sondeos; los únicos temporizadores existen mientras hay algo pendiente.
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
    time::{Duration, Instant, SystemTime},
};

use chrono::NaiveDate;
use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};
use the_vault::{
    clipboard,
    core::Core,
    generator::{self, GeneratorOptions, Mode},
    startmenu,
    model::{
        ApiKeyInput, CodesInput, CommandInput, EntryInput, EntryKind, EntrySummary, LoginInput, NoteInput,
        VaultError,
    },
    settings::{Settings, Theme as ThemeSetting},
    view,
};
use uuid::Uuid;
use zeroize::Zeroize;

use crate::{AppWindow, CodeItem, Detail, FormData, GenOptions, Glyph, GlyphLine, Row, State, TagLine, Theme};

const PLATES: usize = 7;
const TOAST_FOR: Duration = Duration::from_millis(2600);
/// Cuánto dura la marca de «Copiado» en el botón.
const FLASH_FOR: Duration = Duration::from_millis(1600);
/// Caracteres por línea de un secreto a la vista (fuente monoespaciada).
const DETAIL_LINE: usize = 36;
const GENERATOR_LINE: usize = 32;
/// Ancho para repartir las etiquetas de un comando (el del detalle con la ventana al mínimo).
const TAGS_WIDTH: f32 = 420.0;

pub(crate) struct Ctl {
    pub(crate) core: Core,
    filter: i32,
    /// Entradas visibles, en el orden de la lista (para moverse con las flechas).
    visible: Vec<Uuid>,
    selected: Option<Uuid>,
    selected_kind: Option<EntryKind>,
    editing: Option<Uuid>,
    /// Modelos de la lista y de los códigos. Se actualizan fila a fila: si se cambiaran
    /// enteros, Slint recrearía las filas y se perdería el hover.
    rows: Rc<VecModel<Row>>,
    codes: Rc<VecModel<CodeItem>>,
    clip_timer: Timer,
    toast_timer: Timer,
    flash_timer: Timer,
    /// Guarda las opciones del generador un momento después del último cambio.
    save_timer: Timer,
}

pub(crate) type Shared = Rc<RefCell<Ctl>>;

pub fn run() -> Result<(), slint::PlatformError> {
    let (ui, ctl) = build()?;
    ui.show()?;
    title_bar(&ui, ui.global::<Theme>().get_dark());
    slint::run_event_loop()?;
    ui.hide()?;

    // Al cerrar, no dejar un secreto en el portapapeles.
    if let Some(seq) = ctl.borrow_mut().core.close() {
        let _ = clipboard::clear_if_unchanged(seq);
    }
    Ok(())
}

/// Crea la ventana con su controlador y abre la bóveda guardada, sin mostrarla todavía.
/// (Las pruebas de extremo a extremo la usan con una ventana sin pantalla.)
pub(crate) fn build() -> Result<(AppWindow, Shared), slint::PlatformError> {
    let ui = AppWindow::new()?;
    let ctl: Shared = Rc::new(RefCell::new(Ctl {
        core: Core::new(Settings::default_path()),
        filter: 0,
        visible: Vec::new(),
        selected: None,
        selected_kind: None,
        editing: None,
        rows: Rc::new(VecModel::default()),
        codes: Rc::new(VecModel::default()),
        clip_timer: Timer::default(),
        toast_timer: Timer::default(),
        flash_timer: Timer::default(),
        save_timer: Timer::default(),
    }));

    {
        let c = ctl.borrow();
        let s = ui.global::<State>();
        s.set_rows(c.rows.clone().into());
        s.set_codes(c.codes.clone().into());
    }
    wire(&ui, &ctl);
    start(&ui, &ctl);
    Ok((ui, ctl))
}

fn start(ui: &AppWindow, ctl: &Shared) {
    let settings = ctl.borrow().core.settings();
    if settings.start_menu {
        Timer::single_shot(Duration::from_millis(1500), || {
            let _ = sync_start_menu(true);
        });
    }
    ui.global::<Theme>().set_mode(theme_index(settings.theme));
    let s = ui.global::<State>();
    s.set_gen_options(gen_options_to_ui(&settings.generator));
    s.set_version(env!("CARGO_PKG_VERSION").into());

    let opened = ctl.borrow_mut().core.open_saved();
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

/// Pone o quita el acceso directo del menú Inicio. Con un `.exe` recién compilado (en
/// `target\`) no hace nada: cambia con cada compilación.
fn sync_start_menu(wanted: bool) -> Result<(), VaultError> {
    let Some(dir) = startmenu::programs_dir() else { return Ok(()) };
    if !wanted {
        return startmenu::remove(&dir);
    }
    let exe = std::env::current_exe()?;
    if startmenu::is_dev_build(&exe) {
        return Ok(());
    }
    startmenu::ensure(&dir, &exe).map(|_| ())
}

fn theme_index(t: ThemeSetting) -> i32 {
    match t {
        ThemeSetting::System => 0,
        ThemeSetting::Light => 1,
        ThemeSetting::Dark => 2,
    }
}

fn theme_from(i: i32) -> ThemeSetting {
    match i {
        1 => ThemeSetting::Light,
        2 => ThemeSetting::Dark,
        _ => ThemeSetting::System,
    }
}

/// Barra de título clara u oscura, a juego con la app (Windows 11).
fn title_bar(ui: &AppWindow, dark: bool) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::{
        Foundation::HWND,
        Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE},
    };
    let handle = ui.window().window_handle();
    let Ok(handle) = handle.window_handle() else { return };
    if let RawWindowHandle::Win32(h) = handle.as_raw() {
        let value: i32 = dark.into();
        unsafe {
            let _ = DwmSetWindowAttribute(
                HWND(h.hwnd.get() as *mut _),
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                (&value as *const i32).cast(),
                std::mem::size_of::<i32>() as u32,
            );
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

/// Fecha local de hoy.
fn today() -> NaiveDate {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    let t = unsafe { GetLocalTime() };
    NaiveDate::from_ymd_opt(t.wYear.into(), t.wMonth.into(), t.wDay.into()).unwrap_or_else(|| {
        let days = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400);
        NaiveDate::default() + chrono::Days::new(days)
    })
}

fn kind_index(k: EntryKind) -> i32 {
    match k {
        EntryKind::Login => 0,
        EntryKind::Codes => 1,
        EntryKind::ApiKey => 2,
        EntryKind::Command => 3,
        EntryKind::Note => 4,
    }
}

fn kind_from(i: i32) -> EntryKind {
    match i {
        1 => EntryKind::Codes,
        2 => EntryKind::ApiKey,
        3 => EntryKind::Command,
        4 => EntryKind::Note,
        _ => EntryKind::Login,
    }
}

fn glyph_model(text: &str, per_line: usize) -> ModelRc<GlyphLine> {
    let lines: Vec<GlyphLine> = view::glyph_lines(text, per_line)
        .into_iter()
        .map(|line| {
            let glyphs: Vec<Glyph> = line.into_iter().map(|(c, class)| Glyph { ch: c.to_string().into(), class }).collect();
            GlyphLine { glyphs: ModelRc::new(VecModel::from(glyphs)) }
        })
        .collect();
    ModelRc::new(VecModel::from(lines))
}

/// Pone `items` en el modelo tocando solo las filas que cambian.
fn sync<T: Clone + PartialEq + 'static>(model: &VecModel<T>, items: Vec<T>) {
    if model.row_count() != items.len() {
        model.set_vec(items);
        return;
    }
    for (i, item) in items.into_iter().enumerate() {
        if model.row_data(i).as_ref() != Some(&item) {
            model.set_row_data(i, item);
        }
    }
}

fn empty<T: Clone + 'static>() -> ModelRc<T> {
    ModelRc::new(VecModel::from(Vec::<T>::new()))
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
    clear_detail(ui, ctl);
    refresh(ui, ctl);
}

fn welcome_result(ui: &AppWindow, ctl: &Shared, result: Result<(), VaultError>) {
    match result {
        Ok(()) => enter_vault(ui, ctl),
        Err(e) => ui.global::<State>().set_welcome_error(e.to_string().into()),
    }
}

// ---------------------------------------------------------------- lista y detalle

fn row_of(e: &EntrySummary, today: NaiveDate) -> Row {
    let (badge, level) = match e.kind {
        EntryKind::Command => (e.interpreter.map(view::interpreter_name).unwrap_or_default().to_string(), 0),
        EntryKind::Codes => match e.codes_left {
            Some((left, total)) => (format!("{left}/{total}"), if left == 0 { 2 } else if left <= 2 { 1 } else { 0 }),
            None => (String::new(), 0),
        },
        EntryKind::ApiKey => match e.expires.map(|d| view::expiry_status(d, today)) {
            Some((_, 2)) => ("Caducada".into(), 2),
            Some((_, 1)) => ("Caduca pronto".into(), 1),
            _ => (String::new(), 0),
        },
        _ => (String::new(), 0),
    };
    Row {
        id: e.id.to_string().into(),
        kind: kind_index(e.kind),
        title: e.title.as_str().into(),
        subtitle: e.subtitle.as_str().into(),
        badge: badge.into(),
        badge_level: level,
        initial: view::initial(&e.title).into(),
        tint: view::tint_index(&e.title, PLATES) as i32,
        favorite: e.favorite,
    }
}

/// Vuelve a buscar con la consulta actual y repinta la lista y los contadores.
fn refresh(ui: &AppWindow, ctl: &Shared) {
    let s = ui.global::<State>();
    let query = s.get_query().to_string();
    let found = ctl.borrow_mut().core.search(&query);
    let found = match found {
        Ok(found) => found,
        Err(e) => return toast(ui, ctl, &e.to_string(), true),
    };
    let counts: Vec<i32> = EntryKind::ALL.iter().map(|k| found.iter().filter(|e| e.kind == *k).count() as i32).collect();
    s.set_counts(ModelRc::new(VecModel::from(counts)));
    s.set_count_all(found.len() as i32);
    s.set_count_favorites(found.iter().filter(|e| e.favorite).count() as i32);

    let filter = ctl.borrow().filter;
    let visible: Vec<&EntrySummary> = found
        .iter()
        .filter(|e| match filter {
            0 => true,
            1 => e.favorite,
            f => kind_index(e.kind) == f - 2,
        })
        .collect();
    let today = today();
    let rows: Vec<Row> = visible.iter().map(|e| row_of(e, today)).collect();
    sync(&ctl.borrow().rows, rows);

    let mut c = ctl.borrow_mut();
    c.visible = visible.iter().map(|e| e.id).collect();
    // Si la entrada elegida ya no existe (borrada fuera), se cierra su detalle.
    if let Some(id) = c.selected {
        if !found.iter().any(|e| e.id == id) {
            drop(c);
            clear_detail(ui, ctl);
        }
    }
}

fn hide_secrets(ui: &AppWindow) {
    let s = ui.global::<State>();
    s.set_revealed(false);
    s.set_secret_lines(empty());
    s.set_note_text(SharedString::new());
    s.set_codes_revealed(false);
}

fn clear_detail(ui: &AppWindow, ctl: &Shared) {
    {
        let mut c = ctl.borrow_mut();
        c.selected = None;
        c.selected_kind = None;
    }
    let s = ui.global::<State>();
    s.set_selected(SharedString::new());
    s.set_has_detail(false);
    ctl.borrow().codes.set_vec(Vec::new());
    hide_secrets(ui);
}

/// Rellena el detalle. Los secretos quedan ocultos: se piden a Rust al pulsar el ojo.
fn show_detail(ui: &AppWindow, ctl: &Shared, id: Uuid) {
    let s = ui.global::<State>();
    let loaded = {
        let mut c = ctl.borrow_mut();
        c.core.get(id).and_then(|e| Ok((e, c.core.meta(id)?)))
    };
    let (entry, meta) = match loaded {
        Ok(x) => x,
        Err(e) => return toast(ui, ctl, &e.to_string(), true),
    };
    let today = today();
    let title = entry.title().to_string();
    let mut d = Detail {
        kind: kind_index(entry.kind()),
        title: title.as_str().into(),
        initial: view::initial(&title).into(),
        tint: view::tint_index(&title, PLATES) as i32,
        favorite: meta.favorite,
        modified: meta.modified.map(|m| view::format_modified(m, today)).unwrap_or_default().into(),
        expiry_level: -1,
        tags: empty(),
        ..Default::default()
    };
    let set_url = |d: &mut Detail, url: &str| {
        d.url = url.into();
        d.can_open = view::web_url(url).is_some();
    };
    match &entry {
        EntryInput::Login(l) => {
            d.username = l.username.as_str().into();
            set_url(&mut d, &l.url);
            d.notes = l.notes.as_str().into();
            if !l.password.is_empty() {
                let (label, level) = view::strength(generator::estimate_bits(&l.password));
                d.strength = format!("Contraseña {}", label.to_lowercase()).into();
                d.strength_level = level;
            }
            d.reused = meta.reused as i32;
            d.has_secret = !l.password.is_empty();
        }
        EntryInput::Codes(c) => {
            d.username = c.account.as_str().into();
            d.notes = c.notes.as_str().into();
            d.codes_total = c.codes.len() as i32;
            d.codes_left = c.codes.iter().filter(|code| !c.used.contains(code)).count() as i32;
        }
        EntryInput::ApiKey(a) => {
            d.key_id = a.key_id.as_str().into();
            d.hint = view::masked_hint(&a.secret).into();
            set_url(&mut d, &a.url);
            d.notes = a.notes.as_str().into();
            if let Some(day) = a.expires {
                let (text, level) = view::expiry_status(day, today);
                d.expiry = text.into();
                d.expiry_level = level;
            }
        }
        EntryInput::Command(c) => {
            d.command = c.command.as_str().into();
            d.interpreter = view::interpreter_name(c.interpreter).into();
            // El ancho más estrecho del detalle: así nunca se salen por la derecha.
            let lines: Vec<TagLine> = view::chip_lines(&c.tags, TAGS_WIDTH)
                .into_iter()
                .map(|line| {
                    let tags: Vec<SharedString> = line.iter().map(|t| t.as_str().into()).collect();
                    TagLine { tags: ModelRc::new(VecModel::from(tags)) }
                })
                .collect();
            d.tags = ModelRc::new(VecModel::from(lines));
            d.notes = c.description.as_str().into();
        }
        EntryInput::Note(_) => {}
    }
    let same = ctl.borrow().selected == Some(id);
    {
        let mut c = ctl.borrow_mut();
        c.selected = Some(id);
        c.selected_kind = Some(entry.kind());
    }
    s.set_selected(id.to_string().into());
    s.set_detail(d);
    // Al cambiar de entrada se ocultan los secretos; al refrescar la misma, se mantienen.
    if !same {
        hide_secrets(ui);
    }
    fill_codes(ctl, &entry, s.get_codes_revealed());
    s.set_has_detail(true);
}

fn fill_codes(ctl: &Shared, entry: &EntryInput, revealed: bool) {
    let items: Vec<CodeItem> = match entry {
        EntryInput::Codes(c) => c
            .codes
            .iter()
            .map(|code| CodeItem {
                code: if revealed { code.as_str().into() } else { SharedString::new() },
                used: c.used.contains(code),
            })
            .collect(),
        _ => Vec::new(),
    };
    sync(&ctl.borrow().codes, items);
}

fn selected(ctl: &Shared) -> Option<Uuid> {
    ctl.borrow().selected
}

fn move_selection(ui: &AppWindow, ctl: &Shared, delta: i32) {
    let next = {
        let c = ctl.borrow();
        if c.visible.is_empty() {
            return;
        }
        let pos = c.selected.and_then(|id| c.visible.iter().position(|v| *v == id));
        let i = match pos {
            Some(p) => (p as i32 + delta).clamp(0, c.visible.len() as i32 - 1) as usize,
            None if delta > 0 => 0,
            None => c.visible.len() - 1,
        };
        c.visible[i]
    };
    show_detail(ui, ctl, next);
}

// ---------------------------------------------------------------- avisos y portapapeles

fn toast(ui: &AppWindow, ctl: &Shared, text: &str, error: bool) {
    let s = ui.global::<State>();
    s.set_toast(text.into());
    s.set_toast_error(error);
    let weak = ui.as_weak();
    ctl.borrow().toast_timer.start(TimerMode::SingleShot, TOAST_FOR, move || {
        if let Some(ui) = weak.upgrade() {
            ui.global::<State>().set_toast(SharedString::new());
        }
    });
}

/// Marca el botón que acaba de copiar (`key`) durante un momento.
fn flash(ui: &AppWindow, ctl: &Shared, key: &str) {
    ui.global::<State>().set_flash(key.into());
    let weak = ui.as_weak();
    ctl.borrow().flash_timer.start(TimerMode::SingleShot, FLASH_FOR, move || {
        if let Some(ui) = weak.upgrade() {
            ui.global::<State>().set_flash(SharedString::new());
        }
    });
}

/// Copia un secreto, lo excluye del historial y programa su borrado.
fn copy_secret(ui: &AppWindow, ctl: &Shared, mut text: String, what: &str, key: &str) {
    let copied = clipboard::copy_secret(&text);
    text.zeroize();
    let seq = match copied {
        Ok(seq) => seq,
        Err(e) => return toast(ui, ctl, &e.to_string(), true),
    };
    let secs = {
        let mut c = ctl.borrow_mut();
        c.core.password_copied(seq, Instant::now());
        c.core.settings().clipboard_seconds
    };
    let s = ui.global::<State>();
    s.set_clip_total(secs.into());
    s.set_clip_left(secs.into());
    flash(ui, ctl, key);
    toast(ui, ctl, &format!("{what}. Se borrará del portapapeles en {}", view::duration_text(secs)), false);

    let (weak, shared) = (ui.as_weak(), ctl.clone());
    // Un poco de margen para que el núcleo ya lo considere vencido.
    let after = Duration::from_secs(secs.into()) + Duration::from_millis(60);
    ctl.borrow().clip_timer.start(TimerMode::SingleShot, after, move || {
        if let Some(ui) = weak.upgrade() {
            clear_clipboard(&ui, &shared, Instant::now());
        }
    });
}

/// Borra el secreto copiado si ya toca (o ya mismo, con `now` en el futuro) y sigue ahí.
fn clear_clipboard(ui: &AppWindow, ctl: &Shared, now: Instant) {
    let due = ctl.borrow_mut().core.tick(now);
    ctl.borrow().clip_timer.stop();
    ui.global::<State>().set_clip_left(0);
    if let Some(seq) = due {
        let _ = clipboard::clear_if_unchanged(seq);
        toast(ui, ctl, "Portapapeles borrado", false);
    }
}

fn copy_plain(ui: &AppWindow, ctl: &Shared, mut text: String, done: &str, key: &str) {
    let r = clipboard::copy_command(&text);
    text.zeroize();
    match r {
        Ok(()) => {
            flash(ui, ctl, key);
            toast(ui, ctl, done, false);
        }
        Err(e) => toast(ui, ctl, &e.to_string(), true),
    }
}

/// Copia un dato de la entrada: los secretos con borrado automático, el resto tal cual.
/// `key` dice qué botón muestra después la marca de copiado.
fn copy_field(ui: &AppWindow, ctl: &Shared, id: Uuid, what: &str, key: &str) {
    let text = ctl.borrow_mut().core.copy_text(id, what);
    let text = match text {
        Ok(t) => t,
        Err(e) => return toast(ui, ctl, &e.to_string(), true),
    };
    match what {
        "password" => copy_secret(ui, ctl, text, "Contraseña copiada", key),
        "secret" => copy_secret(ui, ctl, text, "Clave copiada", key),
        "note" => copy_secret(ui, ctl, text, "Nota copiada", key),
        "username" => copy_plain(ui, ctl, text, "Usuario copiado", key),
        "key_id" => copy_plain(ui, ctl, text, "ID copiado", key),
        "url" => copy_plain(ui, ctl, text, "Dirección copiada", key),
        _ => copy_plain(ui, ctl, text, "Comando copiado", key),
    }
}

/// Doble clic o botón de copiar en la lista: lo principal de cada tipo.
fn quick_copy(ui: &AppWindow, ctl: &Shared, id: Uuid, kind: EntryKind) {
    let key = format!("row:{id}");
    match kind {
        EntryKind::Login => copy_field(ui, ctl, id, "password", &key),
        EntryKind::ApiKey => copy_field(ui, ctl, id, "secret", &key),
        EntryKind::Command => copy_field(ui, ctl, id, "command", &key),
        EntryKind::Note => copy_field(ui, ctl, id, "note", &key),
        EntryKind::Codes => {
            if selected(ctl) != Some(id) {
                show_detail(ui, ctl, id);
            }
            use_next_code(ui, ctl, id, &key);
        }
    }
}

fn use_next_code(ui: &AppWindow, ctl: &Shared, id: Uuid, key: &str) {
    let code = ctl.borrow_mut().core.use_next_code(id);
    match code {
        Ok(code) => {
            refresh(ui, ctl);
            show_detail(ui, ctl, id);
            copy_secret(ui, ctl, code, "Código copiado y tachado", key);
        }
        Err(e) => toast(ui, ctl, &e.to_string(), true),
    }
}

/// Abre una dirección http(s) en el navegador predeterminado.
fn open_in_browser(url: &str) -> bool {
    use windows::{
        core::{w, HSTRING},
        Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    };
    let Some(url) = view::web_url(url) else { return false };
    let result = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(url), None, None, SW_SHOWNORMAL) };
    // ShellExecute devuelve un valor mayor que 32 si ha ido bien.
    result.0 as usize > 32
}

// ---------------------------------------------------------------- formularios

fn open_form(ui: &AppWindow, ctl: &Shared, mode: &str, form: FormData, editing: Option<Uuid>) {
    let s = ui.global::<State>();
    ctl.borrow_mut().editing = editing;
    s.set_form(form);
    s.set_form_error(SharedString::new());
    s.set_form_info(SharedString::new());
    s.set_form_conflict(false);
    s.set_show_new_menu(false);
    hide_secrets(ui);
    // Cambiar de modo vuelve a crear el formulario con los datos nuevos.
    s.set_mode("view".into());
    s.set_mode(mode.into());
}

fn form_of(entry: &EntryInput) -> FormData {
    let mut f = FormData { kind: kind_index(entry.kind()), interpreter: "PowerShell".into(), ..Default::default() };
    match entry {
        EntryInput::Login(l) => {
            f.title = l.site.as_str().into();
            f.username = l.username.as_str().into();
            f.secret = l.password.as_str().into();
            f.url = l.url.as_str().into();
            f.notes = l.notes.as_str().into();
        }
        EntryInput::Codes(c) => {
            f.title = c.title.as_str().into();
            f.username = c.account.as_str().into();
            f.codes = c.codes.join("\n").into();
            f.notes = c.notes.as_str().into();
        }
        EntryInput::ApiKey(a) => {
            f.title = a.title.as_str().into();
            f.username = a.key_id.as_str().into();
            f.secret = a.secret.as_str().into();
            f.url = a.url.as_str().into();
            f.expires = a.expires.map(view::input_date).unwrap_or_default().into();
            f.notes = a.notes.as_str().into();
        }
        EntryInput::Command(c) => {
            f.title = c.title.as_str().into();
            f.command = c.command.as_str().into();
            f.interpreter = view::interpreter_name(c.interpreter).into();
            f.tags = c.tags.join(", ").into();
            f.notes = c.description.as_str().into();
        }
        EntryInput::Note(n) => {
            f.title = n.title.as_str().into();
            f.notes = n.text.as_str().into();
        }
    }
    f
}

/// Convierte el formulario en una entrada. Al editar códigos, conserva cuáles estaban usados.
fn input_of(f: &FormData, previous: Option<&EntryInput>) -> Result<EntryInput, String> {
    let s = |x: &SharedString| x.to_string();
    Ok(match kind_from(f.kind) {
        EntryKind::Login => EntryInput::Login(LoginInput {
            site: s(&f.title),
            url: s(&f.url),
            username: s(&f.username),
            password: s(&f.secret),
            notes: s(&f.notes),
        }),
        EntryKind::Codes => EntryInput::Codes(CodesInput {
            title: s(&f.title),
            account: s(&f.username),
            codes: view::parse_codes(&f.codes),
            used: match previous {
                Some(EntryInput::Codes(c)) => c.used.clone(),
                _ => Vec::new(),
            },
            notes: s(&f.notes),
        }),
        EntryKind::ApiKey => EntryInput::ApiKey(ApiKeyInput {
            title: s(&f.title),
            key_id: s(&f.username),
            secret: s(&f.secret),
            url: s(&f.url),
            expires: view::parse_date(&f.expires)?,
            notes: s(&f.notes),
        }),
        EntryKind::Command => EntryInput::Command(CommandInput {
            title: s(&f.title),
            command: s(&f.command),
            interpreter: view::parse_interpreter(&f.interpreter),
            tags: view::parse_tags(&f.tags),
            description: s(&f.notes),
        }),
        EntryKind::Note => EntryInput::Note(NoteInput { title: s(&f.title), text: s(&f.notes) }),
    })
}

fn save_entry(ui: &AppWindow, ctl: &Shared, form: FormData) {
    let s = ui.global::<State>();
    let editing = ctl.borrow().editing;
    let previous = editing.and_then(|id| ctl.borrow_mut().core.get(id).ok());
    let input = match input_of(&form, previous.as_ref()) {
        Ok(input) => input,
        Err(message) => {
            s.set_form_conflict(false);
            return s.set_form_error(message.into());
        }
    };
    s.set_busy(true);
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
            s.set_form(FormData::default());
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

fn gen_options_from_ui(o: &GenOptions) -> GeneratorOptions {
    GeneratorOptions {
        mode: match o.mode {
            1 => Mode::Memorable,
            2 => Mode::Pin,
            _ => Mode::Random,
        },
        length: o.length.clamp(8, 128) as u8,
        upper: o.upper,
        lower: o.lower,
        digits: o.digits,
        symbols: o.symbols,
        exclude_similar: o.similar,
        words: o.words.clamp(3, 10) as u8,
        separator: o.separator.chars().next().unwrap_or('-'),
        capitalize: o.capitalize,
        number: o.number,
        pin_length: o.pin_length.clamp(4, 12) as u8,
    }
}

fn gen_options_to_ui(o: &GeneratorOptions) -> GenOptions {
    GenOptions {
        mode: match o.mode {
            Mode::Random => 0,
            Mode::Memorable => 1,
            Mode::Pin => 2,
        },
        length: o.length.into(),
        upper: o.upper,
        lower: o.lower,
        digits: o.digits,
        symbols: o.symbols,
        similar: o.exclude_similar,
        words: o.words.into(),
        separator: o.separator.to_string().into(),
        capitalize: o.capitalize,
        number: o.number,
        pin_length: o.pin_length.into(),
    }
}

fn regenerate(ui: &AppWindow, ctl: &Shared, opts: &GenOptions) {
    let s = ui.global::<State>();
    let options = gen_options_from_ui(opts);
    match generator::generate(&options) {
        Ok(mut g) => {
            let (label, level) = view::strength(g.entropy_bits);
            s.set_gen_lines(glyph_model(&g.password, GENERATOR_LINE));
            s.set_gen_password(g.password.as_str().into());
            g.password.zeroize();
            s.set_gen_strength(label.into());
            s.set_gen_level(level);
            s.set_gen_detail(format!("≈ {:.0} bits. {}", g.entropy_bits, view::crack_phrase(g.entropy_bits)).into());
        }
        Err(e) => {
            s.set_gen_lines(empty());
            s.set_gen_password(SharedString::new());
            s.set_gen_strength(e.to_string().into());
            s.set_gen_level(0);
            s.set_gen_detail(SharedString::new());
        }
    }
    remember_generator(ctl, options);
}

/// Guarda las opciones del generador un segundo después del último cambio (no en cada paso
/// del deslizador).
fn remember_generator(ctl: &Shared, options: GeneratorOptions) {
    let shared = ctl.clone();
    ctl.borrow().save_timer.start(TimerMode::SingleShot, Duration::from_millis(900), move || {
        let mut c = shared.borrow_mut();
        let settings = c.core.settings();
        if settings.generator != options {
            let _ = c.core.set_settings(Settings { generator: options.clone(), ..settings });
        }
    });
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
        let Some(path) = kdbx_dialog().set_title("Dónde guardar la bóveda").set_file_name("boveda.kdbx").save_file() else { return };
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
        let s = ui.global::<State>();
        if s.get_mode() != "view" {
            s.set_mode("view".into());
        }
        show_detail(ui, ctl, id);
    });
    on!(on_quick_copy, |ui, ctl, row| {
        let Ok(id) = Uuid::parse_str(&row.id) else { return };
        quick_copy(ui, ctl, id, kind_from(row.kind));
    });
    {
        let weak = ui.as_weak();
        let shared = ctl.clone();
        ui.on_move_selection(move |d| {
            if let Some(ui) = weak.upgrade() {
                move_selection(&ui, &shared, d);
            }
        });
    }

    // Detalle
    on!(on_reveal, |ui, ctl, show| {
        let s = ui.global::<State>();
        let Some(id) = selected(ctl).filter(|_| show) else {
            return hide_secrets_keep_codes(ui);
        };
        let entry = ctl.borrow_mut().core.get(id);
        match entry {
            Ok(EntryInput::Login(l)) => s.set_secret_lines(glyph_model(&l.password, DETAIL_LINE)),
            Ok(EntryInput::ApiKey(a)) => s.set_secret_lines(glyph_model(&a.secret, DETAIL_LINE)),
            Ok(EntryInput::Note(n)) => s.set_note_text(n.text.as_str().into()),
            Ok(_) => return,
            Err(e) => return toast(ui, ctl, &e.to_string(), true),
        }
        s.set_revealed(true);
    });
    on!(on_reveal_codes, |ui, ctl, show| {
        let Some(id) = selected(ctl) else { return };
        let entry = ctl.borrow_mut().core.get(id);
        match entry {
            Ok(entry) => {
                ui.global::<State>().set_codes_revealed(show);
                fill_codes(ctl, &entry, show);
            }
            Err(e) => toast(ui, ctl, &e.to_string(), true),
        }
    });
    on!(on_copy_field, |ui, ctl, what| {
        if let Some(id) = selected(ctl) {
            copy_field(ui, ctl, id, &what, &what);
        }
    });
    on!(on_copy_code, |ui, ctl, index| {
        let Some(id) = selected(ctl) else { return };
        let code = ctl.borrow_mut().core.code(id, index.max(0) as usize);
        match code {
            Ok(code) => copy_secret(ui, ctl, code, "Código copiado", &format!("code:{index}")),
            Err(e) => toast(ui, ctl, &e.to_string(), true),
        }
    });
    on!(on_toggle_code, |ui, ctl, index| {
        let Some(id) = selected(ctl) else { return };
        let index = index.max(0) as usize;
        let used = ui.global::<State>().get_codes().row_data(index).is_some_and(|c| c.used);
        let r = ctl.borrow_mut().core.set_code_used(id, index, !used);
        match r {
            Ok(()) => {
                refresh(ui, ctl);
                show_detail(ui, ctl, id);
            }
            Err(e) => toast(ui, ctl, &e.to_string(), true),
        }
    });
    on!(on_use_next_code, |ui, ctl| {
        if let Some(id) = selected(ctl) {
            use_next_code(ui, ctl, id, "next");
        }
    });
    on!(on_toggle_favorite, |ui, ctl| {
        let Some(id) = selected(ctl) else { return };
        let favorite = !ui.global::<State>().get_detail().favorite;
        let r = ctl.borrow_mut().core.set_favorite(id, favorite);
        match r {
            Ok(()) => {
                refresh(ui, ctl);
                show_detail(ui, ctl, id);
                toast(ui, ctl, if favorite { "Añadida a favoritos" } else { "Quitada de favoritos" }, false);
            }
            Err(e) => toast(ui, ctl, &e.to_string(), true),
        }
    });
    on!(on_open_url, |ui, ctl| {
        let url = ui.global::<State>().get_detail().url.to_string();
        if !open_in_browser(&url) {
            toast(ui, ctl, "No se pudo abrir esa dirección", true);
        }
    });

    // Formularios
    on!(on_new_entry, |ui, ctl, kind| {
        let form = FormData { kind: kind.clamp(0, 4), interpreter: "PowerShell".into(), ..Default::default() };
        open_form(ui, ctl, "new", form, None);
    });
    on!(on_edit, |ui, ctl| {
        let Some(id) = selected(ctl) else { return };
        let entry = ctl.borrow_mut().core.get(id);
        match entry {
            Ok(entry) => open_form(ui, ctl, "edit", form_of(&entry), Some(id)),
            Err(e) => toast(ui, ctl, &e.to_string(), true),
        }
    });
    on!(on_save, |ui, ctl, form| { save_entry(ui, ctl, form); });
    on!(on_cancel_form, |ui, _ctl| {
        let s = ui.global::<State>();
        s.set_mode("view".into());
        s.set_form(FormData::default());
    });
    on!(on_reload, |ui, ctl| {
        let r = ctl.borrow_mut().core.reload();
        let s = ui.global::<State>();
        match r {
            Ok(()) => {
                refresh(ui, ctl);
                s.set_form_conflict(false);
                s.set_form_error(SharedString::new());
                s.set_form_info("Bóveda recargada. Guarda otra vez para aplicar tus cambios.".into());
            }
            Err(e) => s.set_form_error(e.to_string().into()),
        }
    });
    on!(on_expiry_preset, |_ui, _ctl, days| {
        let day = today() + chrono::Days::new(days.max(0) as u64);
        SharedString::from(view::input_date(day))
    });
    on!(on_count_codes, |_ui, _ctl, text| { view::parse_codes(&text).len() as i32 });

    // Borrar
    on!(on_ask_delete, |ui, _ctl| { ui.global::<State>().set_confirm_delete(true); });
    on!(on_do_delete, |ui, ctl| {
        let s = ui.global::<State>();
        s.set_confirm_delete(false);
        let Some(id) = selected(ctl) else { return };
        let r = ctl.borrow_mut().core.delete(id);
        match r {
            Ok(()) => {
                clear_detail(ui, ctl);
                refresh(ui, ctl);
                toast(ui, ctl, "Borrada", false);
            }
            Err(e) => toast(ui, ctl, &e.to_string(), true),
        }
    });

    // Generador
    on!(on_open_generator, |ui, ctl, for_form| {
        let s = ui.global::<State>();
        s.set_gen_for_form(for_form);
        regenerate(ui, ctl, &s.get_gen_options());
        s.set_show_generator(true);
    });
    on!(on_regenerate, |ui, ctl, opts| { regenerate(ui, ctl, &opts); });
    on!(on_copy_generated, |ui, ctl| {
        let pw = ui.global::<State>().get_gen_password().to_string();
        if !pw.is_empty() {
            copy_secret(ui, ctl, pw, "Contraseña copiada", "generated");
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
        s.set_set_theme(theme_index(settings.theme));
        s.set_set_start_menu(settings.start_menu);
        s.set_set_vault_path(path.map(|p| p.display().to_string()).unwrap_or_default().into());
        s.set_set_info(SharedString::new());
        s.set_set_error(SharedString::new());
        s.set_show_settings(true);
    });
    on!(on_preview_theme, |ui, ctl, mode| {
        // -1: volver al tema guardado (al cancelar).
        let mode = if mode < 0 { theme_index(ctl.borrow().core.settings().theme) } else { mode };
        ui.global::<Theme>().set_mode(mode);
    });
    on!(on_save_settings, |ui, ctl, secs, theme, start_menu| {
        let s = ui.global::<State>();
        let settings = Settings {
            clipboard_seconds: secs.clamp(5, 300) as u16,
            theme: theme_from(theme),
            start_menu,
            ..ctl.borrow().core.settings()
        };
        let r = ctl.borrow_mut().core.set_settings(settings);
        match r {
            Ok(()) => {
                if let Err(e) = sync_start_menu(start_menu) {
                    return s.set_set_error(e.to_string().into());
                }
                ui.global::<Theme>().set_mode(theme);
                s.set_show_settings(false);
                toast(ui, ctl, "Ajustes guardados", false);
            }
            Err(e) => s.set_set_error(e.to_string().into()),
        }
    });
    on!(on_export_copy, |ui, ctl| {
        let s = ui.global::<State>();
        let vault = ctl.borrow().core.status().vault_path;
        let days = (today() - NaiveDate::default()).num_days();
        let name = view::backup_name(vault.as_deref(), days);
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
    on!(on_clear_clipboard, |ui, ctl| {
        // Un instante muy lejano: lo pendiente ya «toca».
        clear_clipboard(ui, ctl, Instant::now() + Duration::from_secs(86_400));
    });
    on!(on_dark_changed, |ui, _ctl, dark| { title_bar(ui, dark); });
}

/// Oculta la contraseña, clave o nota, pero deja los códigos como estén.
fn hide_secrets_keep_codes(ui: &AppWindow) {
    let s = ui.global::<State>();
    s.set_revealed(false);
    s.set_secret_lines(empty());
    s.set_note_text(SharedString::new());
}
