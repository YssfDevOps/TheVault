//! Prueba de extremo a extremo sin ventana: la interfaz y el controlador reales sobre una
//! bóveda de prueba con casos límite. Simula el ratón, comprueba fallos conocidos y guarda
//! capturas de cada pantalla.
//!
//! `cargo run --example e2e -- <carpeta> [oscuro]`
//!
//! Usa un `%LOCALAPPDATA%` temporal (nunca la bóveda real). Copia secretos de prueba al
//! portapapeles de Windows y lo deja vacío al terminar.
use std::{cell::Cell, path::PathBuf, rc::Rc, time::Duration};

use chrono::NaiveDate;
use i_slint_backend_testing::ElementHandle;
use slint::{
    platform::{
        software_renderer::{MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType},
        PointerEventButton, WindowEvent,
    },
    ComponentHandle, LogicalPosition, Model, PhysicalSize,
};
use the_vault::{
    core::Core,
    model::{ApiKeyInput, CodesInput, CommandInput, EntryInput, Interpreter, LoginInput, NoteInput},
    settings::Settings,
};

slint::include_modules!();

#[path = "../src/app.rs"]
#[allow(dead_code)]
mod app;

struct Headless(Rc<MinimalSoftwareWindow>);

impl slint::platform::Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn slint::platform::WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

thread_local! {
    static FAILS: Cell<u32> = const { Cell::new(0) };
}

fn check(ok: bool, what: &str) {
    if ok {
        println!("  ok    {what}");
    } else {
        println!("  FALLA {what}");
        FAILS.with(|f| f.set(f.get() + 1));
    }
}

/// Deja correr temporizadores y animaciones durante `ms` milisegundos de tiempo real.
fn run_for(ms: u64) {
    let end = std::time::Instant::now() + Duration::from_millis(ms);
    loop {
        slint::platform::update_timers_and_animations();
        if std::time::Instant::now() >= end {
            break;
        }
        std::thread::sleep(Duration::from_millis(8));
    }
}

struct Shots {
    window: Rc<MinimalSoftwareWindow>,
    out: PathBuf,
    size: (u32, u32),
}

impl Shots {
    fn take(&self, name: &str) {
        let (w, h) = self.size;
        slint::platform::update_timers_and_animations();
        let mut buf = vec![PremultipliedRgbaColor::default(); (w * h) as usize];
        self.window.request_redraw();
        self.window.draw_if_needed(|r| {
            r.render(&mut buf, w as usize);
        });
        let bytes: Vec<u8> = buf.iter().flat_map(|p| [p.red, p.green, p.blue, p.alpha]).collect();
        let file = std::fs::File::create(self.out.join(format!("{name}.png"))).unwrap();
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(&bytes).unwrap();
        println!("  foto  {name}");
    }
}

fn find(ui: &AppWindow, label: &str) -> Option<ElementHandle> {
    ElementHandle::find_by_accessible_label(ui, label).find(|e| e.is_valid())
}

fn center(e: &ElementHandle) -> LogicalPosition {
    let p = e.absolute_position();
    let s = e.size();
    LogicalPosition::new(p.x + s.width / 2.0, p.y + s.height / 2.0)
}

fn hover(ui: &AppWindow, at: LogicalPosition) {
    ui.window().dispatch_event(WindowEvent::PointerMoved { position: at });
}

fn click(ui: &AppWindow, at: LogicalPosition) {
    let w = ui.window();
    w.dispatch_event(WindowEvent::PointerMoved { position: at });
    w.dispatch_event(WindowEvent::PointerPressed { position: at, button: PointerEventButton::Left });
    w.dispatch_event(WindowEvent::PointerReleased { position: at, button: PointerEventButton::Left });
}

/// Bóveda con casos límite.
fn seed(dir: &std::path::Path) -> Vec<(&'static str, uuid::Uuid)> {
    let mut core = Core::new(Settings::default_path());
    core.create_vault(&dir.join("prueba.kdbx")).unwrap();
    let long_pw: String = "aB3$kZ9!mQ2@xY7#pL5%".repeat(7)[..128].to_string();
    let jwt = format!(
        "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.{}.{}",
        "eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiaWF0IjoxNTE2MjM5MDIyfQ".repeat(4),
        "SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c"
    );
    let mut ids = Vec::new();
    let mut add = |name: &'static str, input: EntryInput| ids.push((name, core.add(input).unwrap()));

    add("login-largo", EntryInput::Login(LoginInput {
        site: "Portal del empleado de la Consejería de Hacienda y Administración Pública (intranet)".into(),
        url: "https://intranet.consejeria-hacienda-administracion-publica.example.gob.es/portal/empleados/acceso?redirect=%2Fnominas%2F2026%2Fdiciembre&lang=es".into(),
        username: "nombre.apellido1.apellido2.departamento.subdireccion@consejeria-hacienda.example.gob.es".into(),
        password: long_pw,
        notes: "Una nota larga. ".repeat(40),
    }));
    add("login-unicode", EntryInput::Login(LoginInput {
        site: "Café ☕ 日本語 Ñandú".into(),
        url: "café.example".into(),
        username: "ñoño".into(),
        password: "contraseña-ñ-€-日本".into(),
        notes: String::new(),
    }));
    add("login-vacio", EntryInput::Login(LoginInput {
        site: "x".into(),
        url: String::new(),
        username: String::new(),
        password: String::new(),
        notes: String::new(),
    }));
    add("api-jwt", EntryInput::ApiKey(ApiKeyInput {
        title: "Token de servicio con un nombre bastante largo para ver cómo se corta".into(),
        key_id: "client-id-0123456789abcdef0123456789abcdef0123456789abcdef0123456789".into(),
        secret: jwt,
        url: "https://console.cloud.example.com/apis/credentials/oauthclient/0123456789-abcdefghijklmnop.apps".into(),
        expires: NaiveDate::from_ymd_opt(2020, 1, 1),
        notes: String::new(),
    }));
    add("codigos-muchos", EntryInput::Codes(CodesInput {
        title: "Cuenta con muchos códigos".into(),
        account: "yo@example.com".into(),
        codes: (0..40).map(|i| format!("{:05}-{:05}-{:05}", i * 7919 % 99999, i * 104729 % 99999, i * 1299709 % 99999)).collect(),
        used: Vec::new(),
        notes: String::new(),
    }));
    add("codigos-gastados", EntryInput::Codes(CodesInput {
        title: "Sin códigos".into(),
        account: String::new(),
        codes: vec!["1111".into(), "2222".into()],
        used: vec!["1111".into(), "2222".into()],
        notes: String::new(),
    }));
    add("comando-largo", EntryInput::Command(CommandInput {
        title: "Comando enorme".into(),
        command: format!(
            "Invoke-WebRequest -Uri https://example.com/{} -OutFile C:\\temp\\x.zip\n{}",
            "a".repeat(220),
            (1..30).map(|i| format!("Write-Host \"línea {i}\"")).collect::<Vec<_>>().join("\n")
        ),
        interpreter: Interpreter::PowerShell,
        tags: (1..=14).map(|i| format!("etiqueta-{i}")).collect(),
        description: "Descripción.".into(),
    }));
    add("nota-larga", EntryInput::Note(NoteInput {
        title: "Nota muy larga".into(),
        text: (1..=120).map(|i| format!("Línea {i} de la nota con algo de texto")).collect::<Vec<_>>().join("\n")
            + "\n"
            + &"sinespacios".repeat(40),
    }));
    for i in 0..30 {
        add("relleno", EntryInput::Login(LoginInput {
            site: format!("sitio{i}.com"),
            url: format!("https://sitio{i}.com"),
            username: format!("usuario{i}"),
            password: format!("Clave-{i}-xyz"),
            notes: String::new(),
        }));
    }
    ids
}

fn main() {
    let out = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "e2e".into()));
    let dark = std::env::args().nth(2).is_some();
    std::fs::create_dir_all(&out).unwrap();
    let data = tempfile::tempdir().unwrap();
    // SAFETY: un solo hilo, antes de leer nada del entorno.
    std::env::set_var("LOCALAPPDATA", data.path());

    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();

    let ids = seed(data.path());
    let id = |name: &str| ids.iter().find(|(n, _)| *n == name).unwrap().1.to_string();

    let (ui, ctl) = app::build().unwrap();
    ui.global::<Theme>().set_mode(if dark { 2 } else { 1 });
    let s = ui.global::<State>();
    let mut shots = Shots { window: window.clone(), out: out.clone(), size: (1180, 740) };
    ui.show().unwrap();
    window.set_size(PhysicalSize::new(1180, 740));
    run_for(50);

    println!("Arranque");
    check(s.get_screen() == "vault", "abre la bóveda guardada");
    check(s.get_rows().row_count() == ids.len(), "lista con todas las entradas");
    check(ctl.borrow().core.settings().clipboard_seconds == 60, "portapapeles a 1 minuto por defecto");

    println!("Hover y copiar desde la lista");
    // Una fila visible cualquiera (la lista está ordenada por nombre).
    let rows = s.get_rows();
    let row_label = (1..rows.row_count()).filter_map(|i| rows.row_data(i)).find(|r| r.kind == 0).unwrap().title.to_string();
    println!("  (fila: {row_label})");
    let row_label = row_label.as_str();
    let row = find(&ui, row_label).expect("fila");
    let copy_label = format!("Copiar {row_label}");
    let hidden = find(&ui, &copy_label).is_none_or(|c| c.computed_opacity() < 0.05);
    check(hidden, "el botón de copiar está oculto sin hover");
    hover(&ui, center(&row));
    run_for(250);
    let copy = find(&ui, &copy_label).expect("botón de copiar de la fila");
    check(copy.computed_opacity() > 0.95, "aparece al pasar el ratón por la fila");
    // Sobre el propio botón: antes desaparecía y volvía a aparecer en bucle.
    let target = center(&copy);
    let mut steady = true;
    for _ in 0..12 {
        hover(&ui, target);
        run_for(25);
        steady &= copy.is_valid() && copy.computed_opacity() > 0.95;
    }
    check(steady, "no parpadea con el ratón encima del botón");
    shots.take("01-hover-copiar");
    click(&ui, center(&copy));
    run_for(60);
    check(s.get_flash().starts_with("row:"), "marca de copiado en la fila");
    check(row.is_valid() && copy.is_valid(), "la fila no se recrea al copiar (mantiene el hover)");
    check(copy.computed_opacity() > 0.95, "el botón sigue visible tras copiar");
    check(s.get_clip_left() == 60, "cuenta atrás de 60 s");
    check(s.get_toast().contains("1 min"), &format!("el aviso dice «1 min»: {}", s.get_toast()));
    run_for(250);
    shots.take("02-copiado");

    println!("Códigos: copiar el siguiente desde la lista");
    s.invoke_set_filter(3);
    run_for(50);
    let codes_row = find(&ui, "Cuenta con muchos códigos").expect("fila de códigos");
    let next_btn = find(&ui, "Copiar el siguiente código de Cuenta con muchos códigos").expect("botón");
    hover(&ui, center(&codes_row));
    run_for(200);
    click(&ui, center(&next_btn));
    run_for(80);
    let left = s.get_detail().codes_left;
    check(left == 39, &format!("tacha un código (quedan {left})"));
    check(codes_row.is_valid(), "la fila de códigos no se recrea");
    let row_badge = s.get_rows().row_data(0).map(|r| r.badge.to_string()).unwrap_or_default();
    check(row_badge == "39/40", &format!("la lista muestra 39/40 ({row_badge})"));
    s.invoke_reveal_codes(true);
    run_for(250);
    shots.take("03-codigos-40");
    // Marcar a mano un código: la rejilla se actualiza sin recrearse.
    let tile = find(&ui, "Código 5 usado").expect("código 5");
    click(&ui, center(&tile));
    run_for(60);
    check(tile.is_valid() && tile.accessible_checked() == Some(true), "marcar un código a mano lo tacha sin recrear la rejilla");
    let gastados = id("codigos-gastados");
    s.invoke_select(gastados.into());
    run_for(250);
    shots.take("04-codigos-gastados");

    println!("Portapapeles: borrar ya");
    s.invoke_clear_clipboard();
    run_for(50);
    check(s.get_clip_left() == 0, "«Borrar ahora» quita la cuenta atrás");
    check(s.get_toast() == "Portapapeles borrado", "y avisa");

    println!("Casos límite en el detalle");
    s.invoke_set_filter(0);
    for (name, file) in [
        ("login-largo", "05-login-largo"),
        ("login-unicode", "06-login-unicode"),
        ("login-vacio", "07-login-vacio"),
        ("api-jwt", "08-api-jwt"),
        ("comando-largo", "09-comando-largo"),
        ("nota-larga", "10-nota-larga"),
    ] {
        s.invoke_select(id(name).into());
        s.invoke_reveal(true);
        run_for(250);
        shots.take(file);
    }

    println!("Contraseña vacía");
    s.invoke_select(id("login-vacio").into());
    run_for(50);
    check(!s.get_detail().has_secret, "el detalle sabe que no hay contraseña");
    check(find(&ui, "Sin contraseña").is_some(), "muestra «Sin contraseña»");
    check(find(&ui, "Mostrar").is_none(), "sin botón de mostrar");
    s.invoke_copy_field("password".into());
    run_for(30);
    check(s.get_toast_error() && s.get_toast() == "Esta entrada no tiene contraseña", &format!("copiar nada avisa: {}", s.get_toast()));
    check(s.get_flash() == "", "sin marca de copiado");

    println!("Formularios con datos largos");
    s.invoke_select(id("login-largo").into());
    s.invoke_edit();
    run_for(250);
    shots.take("11-editar-largo");
    s.invoke_cancel_form();
    s.invoke_select(id("comando-largo").into());
    s.invoke_edit();
    run_for(250);
    shots.take("12-editar-comando");
    s.invoke_cancel_form();

    println!("Generador al máximo");
    let mut o = s.get_gen_options();
    o.length = 64;
    s.invoke_open_generator(false);
    s.invoke_regenerate(o);
    run_for(300);
    check(s.get_gen_password().chars().count() == 64, "genera 64 caracteres");
    shots.take("13-generador-64");
    s.set_show_generator(false);

    println!("Ajustes");
    s.invoke_open_settings();
    run_for(16);
    let dialog = ElementHandle::find_by_accessible_label(&ui, "Ajustes")
        .find(|e| e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Groupbox))
        .expect("diálogo");
    let first = dialog.computed_opacity();
    let y0 = dialog.absolute_position().y;
    run_for(300);
    println!("  (y {y0} → {})", dialog.absolute_position().y);
    check(first < 0.9 && dialog.computed_opacity() > 0.99, &format!("el diálogo entra con un fundido ({first:.2} → 1)"));
    check(s.get_set_seconds() == 60, "ajustes muestran 1 minuto");
    shots.take("14-ajustes");
    s.set_show_settings(false);

    println!("Ventana mínima (920 × 580)");
    s.invoke_select(id("login-largo").into());
    shots.size = (920, 580);
    window.set_size(PhysicalSize::new(920, 580));
    run_for(250);
    let nuevo = find(&ui, "Nuevo").expect("botón Nuevo");
    check(nuevo.size().width < 60.0, &format!("barra lateral compacta ({} px)", nuevo.size().width));
    shots.take("15-minima");
    s.invoke_open_settings();
    run_for(300);
    let card = ElementHandle::find_by_accessible_label(&ui, "Ajustes")
        .find(|e| e.accessible_role() == Some(i_slint_backend_testing::AccessibleRole::Groupbox))
        .expect("diálogo");
    let bottom = card.absolute_position().y + card.size().height;
    check(bottom <= 580.0, &format!("el diálogo de ajustes cabe en la ventana mínima (acaba en {bottom} px)"));
    shots.take("15b-minima-ajustes");
    s.set_show_settings(false);
    s.invoke_select(id("comando-largo").into());
    run_for(250);
    shots.take("16-minima-comando");

    // Deja el portapapeles vacío si aún tiene un secreto de prueba.
    s.invoke_clear_clipboard();
    ui.hide().unwrap();
    let fails = FAILS.with(|f| f.get());
    println!("\n{} fallos", fails);
    std::process::exit(if fails == 0 { 0 } else { 1 });
}
