//! Lógica pequeña de la interfaz, sin dependencias de la ventana: así se puede probar.
use std::path::Path;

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

#[cfg(test)]
mod tests {
    use super::*;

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
