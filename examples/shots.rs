//! Renderiza las pantallas con datos de ejemplo a PNG, sin abrir ventanas:
//! `cargo run --example shots -- <carpeta> [oscuro]`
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

const W: u32 = 1180;
const H: u32 = 740;

fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

#[allow(clippy::too_many_arguments)]
fn row(id: &str, kind: i32, title: &str, sub: &str, badge: &str, level: i32, tint: i32, fav: bool) -> Row {
    Row {
        id: id.into(),
        kind,
        title: title.into(),
        subtitle: sub.into(),
        badge: badge.into(),
        badge_level: level,
        initial: title[..1].to_uppercase().into(),
        tint,
        favorite: fav,
    }
}

fn glyphs(text: &str, per_line: usize) -> ModelRc<GlyphLine> {
    let chars: Vec<char> = text.chars().collect();
    model(
        chars
            .chunks(per_line)
            .map(|line| GlyphLine {
                glyphs: model(
                    line.iter()
                        .map(|c| Glyph {
                            ch: c.to_string().into(),
                            class: if c.is_ascii_digit() { 1 } else if c.is_alphabetic() { 0 } else { 2 },
                        })
                        .collect(),
                ),
            })
            .collect(),
    )
}

fn base(s: &State) {
    s.set_screen("vault".into());
    s.set_rows(model(vec![
        row("a", 0, "Banco Santander", "titular", "", 0, 3, true),
        row("b", 0, "GitHub", "yo@correo.es", "", 0, 1, true),
        row("c", 1, "Google", "yo@gmail.com", "7/10", 0, 0, false),
        row("d", 2, "OpenAI", "platform.openai.com", "", 0, 0, false),
        row("e", 3, "Vaciar la caché DNS", "Cuando una web no carga tras cambiar el DNS", "PowerShell", 0, 0, false),
        row("f", 2, "Stripe (pruebas)", "dashboard.stripe.com", "Caduca pronto", 1, 0, false),
        row("g", 0, "Netflix", "familia@correo.es", "", 0, 5, false),
        row("h", 4, "Wifi de casa", "", "", 0, 0, false),
        row("i", 1, "Microsoft", "yo@outlook.com", "1/8", 1, 0, false),
        row("j", 0, "Steam", "jugador_77", "", 0, 4, false),
    ]));
    s.set_counts(model(vec![4, 2, 2, 1, 1]));
    s.set_count_all(10);
    s.set_count_favorites(2);
}

fn detail(kind: i32, title: &str) -> Detail {
    Detail {
        kind,
        title: title.into(),
        initial: title[..1].to_uppercase().into(),
        tint: 1,
        modified: "Hace 3 días".into(),
        expiry_level: -1,
        tags: model(Vec::<TagLine>::new()),
        ..Default::default()
    }
}

fn login_detail(s: &State) {
    s.set_selected("b".into());
    s.set_has_detail(true);
    s.set_detail(Detail {
        favorite: true,
        username: "yo@correo.es".into(),
        url: "https://github.com/login".into(),
        can_open: true,
        notes: "Cuenta personal. La verificación en dos pasos está en el móvil.".into(),
        strength: "Contraseña muy fuerte".into(),
        strength_level: 4,
        reused: 0,
        has_secret: true,
        ..detail(0, "GitHub")
    });
}

fn codes_detail(s: &State) {
    s.set_selected("c".into());
    s.set_has_detail(true);
    s.set_detail(Detail { username: "yo@gmail.com".into(), codes_left: 7, codes_total: 10, ..detail(1, "Google") });
    let codes = ["4821 7730", "1958 0446", "6603 2917", "8842 1150", "3071 6684", "5529 9013", "7716 3348", "2290 5571", "9464 0832", "0187 2265"];
    s.set_codes(model(codes.iter().enumerate().map(|(i, c)| CodeItem { code: (*c).into(), used: i < 3 }).collect()));
    s.set_codes_revealed(true);
}

fn api_detail(s: &State) {
    s.set_selected("d".into());
    s.set_has_detail(true);
    s.set_detail(Detail {
        url: "https://platform.openai.com/api-keys".into(),
        can_open: true,
        hint: "••••••••Q7vX".into(),
        expiry: "Caduca en 12 días".into(),
        expiry_level: 1,
        notes: "Proyecto personal. Límite de gasto: 20 € al mes.".into(),
        ..detail(2, "OpenAI")
    });
    s.set_revealed(true);
    s.set_secret_lines(glyphs("sk-proj-4fT9xQ2mLr8Vb7Kp1NwZ6sYc3HdQ7vX", 36));
}

fn command_detail(s: &State) {
    s.set_selected("e".into());
    s.set_has_detail(true);
    s.set_detail(Detail {
        command: "ipconfig /flushdns\nClear-DnsClientCache".into(),
        interpreter: "PowerShell".into(),
        tags: model(vec![TagLine { tags: model(vec![SharedString::from("red"), SharedString::from("windows")]) }]),
        notes: "Cuando una web no carga tras cambiar el DNS del router.".into(),
        ..detail(3, "Vaciar la caché DNS")
    });
}

fn gen(s: &State, mode: i32) {
    let (pw, strength, level, info) = match mode {
        1 => ("Tirula-Bakemo-Sorine7-Lupavi", "Muy fuerte", 4, "≈ 82 bits. Un equipo dedicado tardaría siglos en adivinarla."),
        2 => ("482915", "Débil", 1, "≈ 20 bits. Un equipo dedicado la adivinaría al instante."),
        _ => ("vR8#qM2!kZp$7wT@xL4n", "Muy fuerte", 4, "≈ 129 bits. Imposible de adivinar por fuerza bruta."),
    };
    let mut o = s.get_gen_options();
    o.mode = mode;
    s.set_gen_options(o);
    s.set_gen_lines(glyphs(pw, 32));
    s.set_gen_password(pw.into());
    s.set_gen_strength(strength.into());
    s.set_gen_level(level);
    s.set_gen_detail(info.into());
    s.set_show_generator(true);
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "shots".into());
    let dark = std::env::args().nth(2).is_some();
    std::fs::create_dir_all(&out).unwrap();
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();

    type Setup = Box<dyn Fn(&State)>;
    let scenes: Vec<(&str, Setup)> = vec![
        ("01-bienvenida", Box::new(|_s: &State| {})),
        ("02-contrasena", Box::new(|s: &State| { base(s); login_detail(s); })),
        ("03-codigos", Box::new(|s: &State| { base(s); codes_detail(s); s.set_filter(3); })),
        ("04-api", Box::new(|s: &State| {
            base(s); api_detail(s);
            s.set_toast("Clave copiada. Se borrará del portapapeles en 1 min".into());
            s.set_clip_total(60); s.set_clip_left(47); s.set_flash("secret".into());
        })),
        ("05-comando", Box::new(|s: &State| { base(s); command_detail(s); s.set_toast("Comando copiado".into()); })),
        ("06-sin-seleccion", Box::new(|s: &State| { base(s); })),
        ("07-boveda-vacia", Box::new(|s: &State| { s.set_screen("vault".into()); })),
        ("08-form-api", Box::new(|s: &State| {
            base(s);
            s.set_form(FormData { kind: 2, title: "OpenAI".into(), secret: "sk-proj-4fT9xQ2mLr8Vb7".into(), url: "platform.openai.com/api-keys".into(), expires: "31/12/2027".into(), ..Default::default() });
            s.set_mode("new".into());
        })),
        ("09-form-codigos", Box::new(|s: &State| {
            base(s);
            s.set_form(FormData { kind: 1, title: "GitHub".into(), username: "yo".into(), codes: "a1b2c-d3e4f\nf5g6h-i7j8k\n9k8j7-h6g5f".into(), ..Default::default() });
            s.set_mode("edit".into());
            s.set_form_conflict(true);
        })),
        ("10-generador", Box::new(|s: &State| { base(s); login_detail(s); gen(s, 0); })),
        ("11-generador-palabras", Box::new(|s: &State| { base(s); login_detail(s); s.set_gen_for_form(true); gen(s, 1); })),
        ("12-ajustes", Box::new(|s: &State| {
            base(s); login_detail(s);
            s.set_set_seconds(60); s.set_set_start_menu(true); s.set_set_vault_path(r"C:\Users\yo\Documents\boveda.kdbx".into());
            s.set_version(env!("CARGO_PKG_VERSION").into());
            s.set_show_settings(true);
        })),
        ("13-nuevo", Box::new(|s: &State| { base(s); login_detail(s); s.set_show_new_menu(true); })),
        ("14-borrar", Box::new(|s: &State| { base(s); login_detail(s); s.set_confirm_delete(true); })),
        ("15-falta-clave", Box::new(|s: &State| { s.set_missing_key(true); s.set_vault_name("boveda.kdbx".into()); s.set_welcome_error("Ese archivo clave no abre esta bóveda".into()); })),
    ];

    for (name, setup) in scenes {
        let ui = AppWindow::new().unwrap();
        ui.global::<Theme>().set_mode(if dark { 2 } else { 1 });
        setup(&ui.global::<State>());
        ui.show().unwrap();
        window.set_size(PhysicalSize::new(W, H));
        // Deja terminar las animaciones de entrada (diálogos, avisos).
        let end = std::time::Instant::now() + std::time::Duration::from_millis(400);
        while std::time::Instant::now() < end {
            slint::platform::update_timers_and_animations();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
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
