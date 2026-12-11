//! Renderiza las pantallas con datos de ejemplo a PNG, sin abrir ventanas:
//! `cargo run --example shots -- <carpeta>`
use std::rc::Rc;

use slint::platform::software_renderer::{MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType};
use slint::{ComponentHandle, ModelRc, PhysicalSize, SharedString, VecModel};

slint::include_modules!();

struct Headless(Rc<MinimalSoftwareWindow>);

impl slint::platform::Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn slint::platform::WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

const W: u32 = 1040;
const H: u32 = 680;

fn row(id: &str, login: bool, title: &str, sub: &str, badge: &str, tint: i32) -> Row {
    Row { id: id.into(), login, title: title.into(), subtitle: sub.into(), badge: badge.into(), initial: title[..1].to_uppercase().into(), tint }
}

fn base(s: &State) {
    s.set_screen("vault".into());
    s.set_rows(ModelRc::new(VecModel::from(vec![
        row("a", true, "Banco Santander", "titular", "", 3),
        row("b", true, "github.com", "yo@correo.es", "", 1),
        row("c", false, "Limpiar caché DNS", "Cuando una web no carga tras cambiar el DNS", "PowerShell", 0),
        row("d", true, "Netflix", "familia@correo.es", "", 5),
        row("e", false, "Ver qué usa un puerto", "netstat con el PID", "CMD", 0),
        row("f", true, "Steam", "jugador_77", "", 4),
    ])));
    s.set_count_logins(4);
    s.set_count_commands(2);
}

fn login_detail(s: &State) {
    s.set_selected("b".into());
    s.set_has_detail(true);
    s.set_detail_login(true);
    s.set_d_title("github.com".into());
    s.set_d_initial("G".into());
    s.set_d_tint(1);
    s.set_d_username("yo@correo.es".into());
    s.set_d_url("https://github.com/login".into());
    s.set_d_notes("Cuenta personal. La verificación en dos pasos está en el móvil.".into());
}

fn command_detail(s: &State) {
    s.set_selected("c".into());
    s.set_has_detail(true);
    s.set_detail_login(false);
    s.set_d_title("Limpiar caché DNS".into());
    s.set_d_command("ipconfig /flushdns\nClear-DnsClientCache".into());
    s.set_d_interpreter("PowerShell".into());
    let tags: Vec<SharedString> = vec!["red".into(), "windows".into()];
    s.set_d_tags(ModelRc::new(VecModel::from(tags)));
    s.set_d_description("Cuando una web no carga tras cambiar el DNS del router.".into());
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "shots".into());
    std::fs::create_dir_all(&out).unwrap();
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();

    let scenes: Vec<(&str, Box<dyn Fn(&State)>)> = vec![
        ("1-bienvenida", Box::new(|_s: &State| {})),
        ("2-login", Box::new(|s: &State| { base(s); login_detail(s); })),
        ("3-login-mostrada", Box::new(|s: &State| {
            base(s); login_detail(s);
            s.set_d_revealed(true); s.set_d_password("x7#Lq!pR2v@9".into());
            s.set_toast("Contraseña copiada".into()); s.set_toast_seconds(17); s.set_toast_total(20);
        })),
        ("4-comando", Box::new(|s: &State| { base(s); command_detail(s); s.set_toast("Comando copiado".into()); })),
        ("5-vacia-seleccion", Box::new(|s: &State| { base(s); })),
        ("6-boveda-vacia", Box::new(|s: &State| { s.set_screen("vault".into()); })),
        ("7-form-login", Box::new(|s: &State| {
            base(s); login_detail(s);
            s.set_form_login(LoginData { site: "github.com".into(), url: "".into(), username: "yo@correo.es".into(), password: "secreta".into(), notes: "".into() });
            s.set_editing(true); s.set_mode("login".into());
            s.set_form_conflict(true);
        })),
        ("8-form-comando", Box::new(|s: &State| {
            base(s);
            s.set_form_command(CommandData { interpreter: "CMD".into(), ..Default::default() });
            s.set_mode("command".into());
        })),
        ("9-generador", Box::new(|s: &State| {
            base(s); login_detail(s);
            s.set_gen_password("vR8#qM2!kZp$7wT@xL4n".into());
            s.set_gen_strength("Muy fuerte".into()); s.set_gen_level(4);
            s.set_gen_for_form(true);
            s.set_show_generator(true);
        })),
        ("10-ajustes", Box::new(|s: &State| {
            base(s); login_detail(s);
            s.set_set_seconds(20); s.set_set_vault_path(r"C:\Users\yo\Documents\boveda.kdbx".into());
            s.set_set_info("Copia guardada: boveda-copia-2026-12-11.kdbx y su clave boveda-copia-2026-12-11.keyx. Guárdalas juntas.".into());
            s.set_show_settings(true);
        })),
        ("11-borrar", Box::new(|s: &State| { base(s); login_detail(s); s.set_confirm_delete(true); })),
        ("12-falta-clave", Box::new(|s: &State| { s.set_missing_key(true); s.set_vault_name("boveda.kdbx".into()); s.set_welcome_error("Ese archivo clave no abre esta bóveda".into()); })),
    ];

    for (name, setup) in scenes {
        let ui = AppWindow::new().unwrap();
        setup(&ui.global::<State>());
        ui.show().unwrap();
        window.set_size(PhysicalSize::new(W, H));
        slint::platform::update_timers_and_animations();
        let mut buf = vec![PremultipliedRgbaColor::default(); (W * H) as usize];
        window.request_redraw();
        window.draw_if_needed(|r| { r.render(&mut buf, W as usize); });
        let bytes: Vec<u8> = buf.iter().flat_map(|p| [p.red, p.green, p.blue, p.alpha]).collect();
        let file = std::fs::File::create(format!("{out}/{name}.png")).unwrap();
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), W, H);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(&bytes).unwrap();
        ui.hide().unwrap();
        println!("{name}");
    }
}
