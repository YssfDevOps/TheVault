//! Lógica pequeña de la interfaz, sin dependencias de la ventana: así se puede probar.
use std::path::Path;

use chrono::{Datelike, NaiveDate, NaiveDateTime};

use crate::model::Interpreter;

/// Letra para la placa de una entrada: el primer carácter alfanumérico, en mayúscula.
pub fn initial(title: &str) -> String {
    title
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_else(|| "#".into())
}

/// Color estable de la placa, elegido por el título (no cambia entre ejecuciones).
pub fn tint_index(title: &str, colors: usize) -> usize {
    let lower = title.trim().to_lowercase();
    let hash = lower.bytes().fold(2166136261u32, |h, b| (h ^ u32::from(b)).wrapping_mul(16777619));
    hash as usize % colors.max(1)
}

/// Etiqueta y nivel (1–4) de fortaleza a partir de los bits de entropía.
pub fn strength(bits: f64) -> (&'static str, i32) {
    match bits {
        b if b < 50.0 => ("Débil", 1),
        b if b < 75.0 => ("Aceptable", 2),
        b if b < 100.0 => ("Fuerte", 3),
        _ => ("Muy fuerte", 4),
    }
}

/// "red, windows ,, red" → ["red", "windows"]
pub fn parse_tags(text: &str) -> Vec<String> {
    let mut tags: Vec<String> = Vec::new();
    for t in text.split(',').map(str::trim).filter(|t| !t.is_empty()) {
        if !tags.iter().any(|x| x.eq_ignore_ascii_case(t)) {
            tags.push(t.to_string());
        }
    }
    tags
}

pub fn interpreter_name(i: Interpreter) -> &'static str {
    match i {
        Interpreter::PowerShell => "PowerShell",
        Interpreter::Cmd => "CMD",
        Interpreter::Bash => "Bash",
    }
}

pub fn parse_interpreter(name: &str) -> Interpreter {
    match name {
        "CMD" | "Cmd" => Interpreter::Cmd,
        "Bash" => Interpreter::Bash,
        _ => Interpreter::PowerShell,
    }
}

/// Fecha civil (año, mes, día) de un número de días desde 1970-01-01.
pub fn civil_date(days: i64) -> (i64, u32, u32) {
    // Algoritmo de Howard Hinnant.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// Nombre propuesto para una copia: `boveda-copia-2026-12-11.kdbx`.
pub fn backup_name(vault: Option<&Path>, days: i64) -> String {
    let base = vault
        .and_then(|p| p.file_stem())
        .and_then(|s| s.to_str())
        .unwrap_or("boveda");
    let (y, m, d) = civil_date(days);
    format!("{base}-copia-{y:04}-{m:02}-{d:02}.kdbx")
}

/// Separa los códigos de respaldo pegados tal como los da cada servicio: uno por línea,
/// en columnas, separados por comas o numerados ("1. 1234 5678").
pub fn parse_codes(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in text.split(['\n', '\r', ',', ';', '\t']) {
        // Varias columnas pegadas en una línea quedan separadas por dos o más espacios.
        for part in line.split("  ") {
            let code = strip_marker(part.trim());
            if !code.is_empty() && !out.iter().any(|c| c == code) {
                out.push(code.to_string());
            }
        }
    }
    out
}

/// Quita viñetas y números de lista: "• ", "- ", "3. ", "03) ".
fn strip_marker(s: &str) -> &str {
    let s = s.trim_start_matches(['•', '·', '*', '–']).trim_start();
    let s = s.strip_prefix("- ").unwrap_or(s);
    let digits = s.chars().take_while(char::is_ascii_digit).count();
    if (1..=2).contains(&digits) {
        let rest = &s[digits..];
        if let Some(r) = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") ")) {
            return r.trim_start();
        }
    }
    s
}

const MONTHS: [&str; 12] = ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sept", "oct", "nov", "dic"];

/// "1 mar 2027"
pub fn format_date(d: NaiveDate) -> String {
    format!("{} {} {}", d.day(), MONTHS[d.month0() as usize], d.year())
}

/// "Hoy", "Ayer", "Hace 5 días" o la fecha.
pub fn format_modified(when: NaiveDateTime, today: NaiveDate) -> String {
    match (today - when.date()).num_days() {
        d if d <= 0 => "Hoy".into(),
        1 => "Ayer".into(),
        d if d < 30 => format!("Hace {d} días"),
        _ => format_date(when.date()),
    }
}

/// Fecha escrita a mano: "2027-03-01", "01/03/2027" o "1-3-2027". Vacío: sin fecha.
pub fn parse_date(text: &str) -> Result<Option<NaiveDate>, String> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let parts: Vec<&str> = t.split(['-', '/', '.']).map(str::trim).collect();
    let nums: Option<Vec<u32>> = parts.iter().map(|p| p.parse().ok()).collect();
    let date = match (nums.as_deref(), parts.first().map(|p| p.len())) {
        (Some(&[y, m, d]), Some(4)) => NaiveDate::from_ymd_opt(y as i32, m, d),
        (Some(&[d, m, y]), _) if y >= 1000 => NaiveDate::from_ymd_opt(y as i32, m, d),
        _ => None,
    };
    date.map(Some).ok_or_else(|| "Escribe la fecha como 31/12/2027".to_string())
}

/// "31/12/2027", para el campo de fecha del formulario.
pub fn input_date(d: NaiveDate) -> String {
    format!("{:02}/{:02}/{}", d.day(), d.month(), d.year())
}

/// Texto y nivel (0 bien, 1 pronto, 2 caducada) de la caducidad de una clave.
pub fn expiry_status(expires: NaiveDate, today: NaiveDate) -> (String, i32) {
    let days = (expires - today).num_days();
    match days {
        d if d < 0 => (format!("Caducó el {}", format_date(expires)), 2),
        0 => ("Caduca hoy".into(), 1),
        1 => ("Caduca mañana".into(), 1),
        d if d <= 30 => (format!("Caduca en {d} días"), 1),
        _ => (format!("Caduca el {}", format_date(expires)), 0),
    }
}

/// Dirección que se puede abrir en el navegador: solo http y https.
/// "github.com/login" → "https://github.com/login".
pub fn web_url(url: &str) -> Option<String> {
    let u = url.trim();
    if u.is_empty() || u.contains(char::is_whitespace) {
        return None;
    }
    let lower = u.to_ascii_lowercase();
    if lower.starts_with("https://") || lower.starts_with("http://") {
        return Some(u.to_string());
    }
    if u.contains("://") || !u.contains('.') || u.starts_with('.') {
        return None;
    }
    Some(format!("https://{u}"))
}

/// Puntos con los últimos 4 caracteres, para reconocer una clave sin mostrarla.
pub fn masked_hint(secret: &str) -> String {
    let n = secret.chars().count();
    if n < 12 {
        return "••••••••••••".into();
    }
    let tail: String = secret.chars().skip(n - 4).collect();
    format!("••••••••{tail}")
}

/// Parte un secreto en líneas de `per_line` caracteres, con el tipo de cada uno para colorearlo.
pub fn glyph_lines(text: &str, per_line: usize) -> Vec<Vec<(char, i32)>> {
    let chars: Vec<(char, i32)> = text.chars().map(|c| (c, crate::generator::char_class(c))).collect();
    chars.chunks(per_line.max(1)).map(<[(char, i32)]>::to_vec).collect()
}

/// Cuánto costaría adivinar una contraseña por fuerza bruta, en palabras.
/// Supone un equipo dedicado que prueba cien mil millones por segundo (un hash rápido).
/// Reparte etiquetas en líneas que caben en `width` píxeles (estimando el ancho de cada
/// una), porque Slint no tiene un layout que salte de línea.
pub fn chip_lines(tags: &[String], width: f32) -> Vec<Vec<String>> {
    const CHAR: f32 = 7.0; // 12 px seminegrita
    const PADDING: f32 = 20.0;
    const GAP: f32 = 6.0;
    let mut lines: Vec<Vec<String>> = Vec::new();
    let mut used = f32::MAX;
    for tag in tags {
        let w = PADDING + CHAR * tag.chars().count() as f32;
        if used + GAP + w > width || lines.is_empty() {
            lines.push(Vec::new());
            used = w;
        } else {
            used += GAP + w;
        }
        lines.last_mut().unwrap().push(tag.clone());
    }
    lines
}

/// Duración corta para avisos: "30 s", "1 min", "1 min 30 s".
pub fn duration_text(secs: u16) -> String {
    match (secs / 60, secs % 60) {
        (0, s) => format!("{s} s"),
        (m, 0) => format!("{m} min"),
        (m, s) => format!("{m} min {s} s"),
    }
}

pub fn crack_phrase(bits: f64) -> &'static str {
    const PER_SECOND: f64 = 1e11;
    let seconds = (bits - 1.0).exp2() / PER_SECOND;
    let year = 365.25 * 86_400.0;
    match seconds {
        s if s < 1.0 => "Un equipo dedicado la adivinaría al instante.",
        s if s < 3_600.0 => "Un equipo dedicado la adivinaría en minutos.",
        s if s < 86_400.0 => "Un equipo dedicado la adivinaría en horas.",
        s if s < year => "Un equipo dedicado la adivinaría en días.",
        s if s < 100.0 * year => "Un equipo dedicado tardaría años en adivinarla.",
        s if s < 1e6 * year => "Un equipo dedicado tardaría siglos en adivinarla.",
        _ => "Imposible de adivinar por fuerza bruta.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chip_lines_wrap_tags() {
        let tags: Vec<String> = ["red", "windows", "dns", "router", "casa"].iter().map(|s| s.to_string()).collect();
        assert_eq!(chip_lines(&tags, 1000.0), vec![tags.clone()]);
        let lines = chip_lines(&tags, 130.0);
        assert!(lines.len() > 1);
        assert_eq!(lines.concat(), tags);
        // Una etiqueta más ancha que la línea va sola, sin perderse.
        assert_eq!(chip_lines(&["x".repeat(80)], 100.0).len(), 1);
        assert!(chip_lines(&[], 100.0).is_empty());
    }

    #[test]
    fn duration_text_is_short() {
        assert_eq!(duration_text(30), "30 s");
        assert_eq!(duration_text(60), "1 min");
        assert_eq!(duration_text(90), "1 min 30 s");
        assert_eq!(duration_text(300), "5 min");
    }

    #[test]
    fn initial_skips_symbols_and_uppercases() {
        assert_eq!(initial("github.com"), "G");
        assert_eq!(initial("  ñu"), "Ñ");
        assert_eq!(initial("@@2fa"), "2");
        assert_eq!(initial("---"), "#");
    }

    #[test]
    fn tint_is_stable_and_case_insensitive() {
        assert_eq!(tint_index("GitHub", 6), tint_index(" github ", 6));
        assert!(tint_index("x", 6) < 6);
        assert_eq!(tint_index("x", 0), 0);
    }

    #[test]
    fn strength_levels() {
        assert_eq!(strength(40.0), ("Débil", 1));
        assert_eq!(strength(60.0), ("Aceptable", 2));
        assert_eq!(strength(90.0), ("Fuerte", 3));
        assert_eq!(strength(130.0), ("Muy fuerte", 4));
    }

    #[test]
    fn tags_are_trimmed_and_unique() {
        assert_eq!(parse_tags(" red, windows ,, Red "), ["red", "windows"]);
        assert!(parse_tags(" , ").is_empty());
    }

    #[test]
    fn interpreter_roundtrip() {
        for i in [Interpreter::PowerShell, Interpreter::Cmd, Interpreter::Bash] {
            assert_eq!(parse_interpreter(interpreter_name(i)), i);
        }
    }

    #[test]
    fn civil_dates() {
        assert_eq!(civil_date(0), (1970, 1, 1));
        assert_eq!(civil_date(11_016), (2000, 2, 29));
        assert_eq!(civil_date(20_798), (2026, 12, 11));
    }

    #[test]
    fn backup_name_uses_vault_name_and_date() {
        assert_eq!(backup_name(Some(Path::new(r"C:\Docs\mía.kdbx")), 20_798), "mía-copia-2026-12-11.kdbx");
        assert_eq!(backup_name(None, 0), "boveda-copia-1970-01-01.kdbx");
    }
}

#[cfg(test)]
mod more_tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn codes_from_common_formats() {
        // Google: dos columnas y grupos con un espacio.
        assert_eq!(parse_codes("1234 5678    2345 6789\n3456 7890    4567 8901\n"), ["1234 5678", "2345 6789", "3456 7890", "4567 8901"]);
        // GitHub: uno por línea.
        assert_eq!(parse_codes("a1b2c-d3e4f\r\nf5g6h-i7j8k\r\n"), ["a1b2c-d3e4f", "f5g6h-i7j8k"]);
        // Numerados, con viñetas, separados por comas, repetidos.
        assert_eq!(parse_codes("1. aaaa\n2) bbbb\n• cccc\n- dddd"), ["aaaa", "bbbb", "cccc", "dddd"]);
        assert_eq!(parse_codes("x1, x2;x3\tx1"), ["x1", "x2", "x3"]);
        // Un código que empieza por cifras no pierde sus cifras.
        assert_eq!(parse_codes("12345678\n10 20"), ["12345678", "10 20"]);
        assert!(parse_codes("  \n ").is_empty());
    }

    #[test]
    fn dates() {
        assert_eq!(format_date(d(2027, 3, 1)), "1 mar 2027");
        assert_eq!(parse_date("2027-03-01"), Ok(Some(d(2027, 3, 1))));
        assert_eq!(parse_date(" 1/3/2027 "), Ok(Some(d(2027, 3, 1))));
        assert_eq!(parse_date("31.12.2027"), Ok(Some(d(2027, 12, 31))));
        assert_eq!(parse_date(""), Ok(None));
        assert!(parse_date("31/02/2027").is_err());
        assert!(parse_date("mañana").is_err());
        assert!(parse_date("1/3/27").is_err());
        assert_eq!(input_date(d(2027, 3, 1)), "01/03/2027");
        assert_eq!(parse_date(&input_date(d(2027, 3, 1))), Ok(Some(d(2027, 3, 1))));
    }

    #[test]
    fn modified_labels() {
        let today = d(2026, 12, 12);
        let at = |day: NaiveDate| day.and_hms_opt(10, 0, 0).unwrap();
        assert_eq!(format_modified(at(today), today), "Hoy");
        assert_eq!(format_modified(at(d(2026, 12, 11)), today), "Ayer");
        assert_eq!(format_modified(at(d(2026, 12, 2)), today), "Hace 10 días");
        assert_eq!(format_modified(at(d(2026, 1, 5)), today), "5 ene 2026");
    }

    #[test]
    fn expiry_levels() {
        let today = d(2026, 12, 12);
        assert_eq!(expiry_status(d(2026, 12, 1), today), ("Caducó el 1 dic 2026".into(), 2));
        assert_eq!(expiry_status(today, today).1, 1);
        assert_eq!(expiry_status(d(2026, 12, 20), today), ("Caduca en 8 días".into(), 1));
        assert_eq!(expiry_status(d(2027, 6, 1), today), ("Caduca el 1 jun 2027".into(), 0));
    }

    #[test]
    fn only_web_urls_open() {
        assert_eq!(web_url("github.com/login").as_deref(), Some("https://github.com/login"));
        assert_eq!(web_url(" https://x.es ").as_deref(), Some("https://x.es"));
        assert_eq!(web_url("HTTP://x.es").as_deref(), Some("HTTP://x.es"));
        for bad in ["", "file:///C:/Windows", "javascript:alert(1)", "cmd.exe /c x", "localhost", "ms-settings:privacy"] {
            assert_eq!(web_url(bad), None, "{bad}");
        }
    }

    #[test]
    fn hint_shows_only_the_end() {
        assert_eq!(masked_hint("sk-proj-1234567890abcd"), "••••••••abcd");
        assert_eq!(masked_hint("corta"), "••••••••••••");
    }
}

#[cfg(test)]
mod glyph_tests {
    use super::*;

    #[test]
    fn lines_split_and_classify() {
        let l = glyph_lines("ab1#cd", 4);
        assert_eq!(l.len(), 2);
        assert_eq!(l[0], [('a', 0), ('b', 0), ('1', 1), ('#', 2)]);
        assert_eq!(l[1], [('c', 0), ('d', 0)]);
        assert!(glyph_lines("", 4).is_empty());
    }

    #[test]
    fn crack_phrases_grow_with_bits() {
        assert!(crack_phrase(20.0).contains("al instante"));
        assert!(crack_phrase(48.0).contains("minutos"));
        assert!(crack_phrase(65.0).contains("años"));
        assert!(crack_phrase(75.0).contains("siglos"));
        assert!(crack_phrase(128.0).contains("Imposible"));
    }
}
