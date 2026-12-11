//! Generador de contraseñas con el generador aleatorio del sistema operativo.
use serde::{Deserialize, Serialize};

use crate::model::VaultError;

pub const MIN_LENGTH: u8 = 8;
pub const MAX_LENGTH: u8 = 128;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratorOptions {
    pub length: u8,
    pub upper: bool,
    pub lower: bool,
    pub digits: bool,
    pub symbols: bool,
    /// Quita caracteres que se confunden al leerlos: I l 1 | O 0 o.
    pub exclude_similar: bool,
}

impl Default for GeneratorOptions {
    fn default() -> Self {
        Self { length: 20, upper: true, lower: true, digits: true, symbols: true, exclude_similar: false }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Generated {
    pub password: String,
    /// Bits de entropía: longitud × log2(tamaño del alfabeto).
    pub entropy_bits: f64,
}

const UPPER: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const LOWER: &str = "abcdefghijklmnopqrstuvwxyz";
const DIGITS: &str = "0123456789";
// Sin comillas, espacios, barra invertida ni acento grave: dan problemas al pegar en consolas.
const SYMBOLS: &str = "!@#$%^&*()-_=+[]{};:,.<>?/";
const SIMILAR: &str = "Il1|O0o";

fn random_err(_: getrandom::Error) -> VaultError {
    VaultError::Io("El generador aleatorio del sistema no respondió".into())
}

/// Número uniforme en `0..n`, descartando los valores que introducirían sesgo.
fn uniform(n: usize) -> Result<usize, VaultError> {
    let n = n as u32;
    let zone = u32::MAX - (u32::MAX % n);
    loop {
        let mut b = [0u8; 4];
        getrandom::fill(&mut b).map_err(random_err)?;
        let v = u32::from_le_bytes(b);
        if v < zone {
            return Ok((v % n) as usize);
        }
    }
}

pub fn generate(opts: &GeneratorOptions) -> Result<Generated, VaultError> {
    if !(MIN_LENGTH..=MAX_LENGTH).contains(&opts.length) {
        return Err(VaultError::Invalid(format!(
            "La longitud debe estar entre {MIN_LENGTH} y {MAX_LENGTH}"
        )));
    }
    let classes: Vec<Vec<char>> = [
        (opts.upper, UPPER),
        (opts.lower, LOWER),
        (opts.digits, DIGITS),
        (opts.symbols, SYMBOLS),
    ]
    .into_iter()
    .filter(|(on, _)| *on)
    .map(|(_, set)| set.chars().filter(|c| !(opts.exclude_similar && SIMILAR.contains(*c))).collect())
    .collect();
    if classes.is_empty() {
        return Err(VaultError::Invalid("Elige al menos un tipo de carácter".into()));
    }
    let pool: Vec<char> = classes.concat();

    // Uno de cada tipo elegido, el resto del conjunto completo, y después se baraja.
    let mut chars = Vec::with_capacity(opts.length.into());
    for class in &classes {
        chars.push(class[uniform(class.len())?]);
    }
    while chars.len() < opts.length.into() {
        chars.push(pool[uniform(pool.len())?]);
    }
    for i in (1..chars.len()).rev() {
        chars.swap(i, uniform(i + 1)?);
    }
    let password: String = chars.iter().collect();
    zeroize::Zeroize::zeroize(&mut chars);
    Ok(Generated { password, entropy_bits: f64::from(opts.length) * (pool.len() as f64).log2() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts(length: u8, upper: bool, lower: bool, digits: bool, symbols: bool) -> GeneratorOptions {
        GeneratorOptions { length, upper, lower, digits, symbols, exclude_similar: false }
    }

    #[test]
    fn default_is_twenty_chars_of_every_class() {
        let g = generate(&GeneratorOptions::default()).unwrap();
        assert_eq!(g.password.chars().count(), 20);
    }

    #[test]
    fn has_every_selected_class() {
        // Con 8 caracteres y 4 clases es fácil que falte una si no se garantiza.
        for _ in 0..300 {
            let p = generate(&opts(8, true, true, true, true)).unwrap().password;
            assert!(p.chars().any(|c| c.is_ascii_uppercase()), "{p}");
            assert!(p.chars().any(|c| c.is_ascii_lowercase()), "{p}");
            assert!(p.chars().any(|c| c.is_ascii_digit()), "{p}");
            assert!(p.chars().any(|c| !c.is_ascii_alphanumeric()), "{p}");
        }
    }

    #[test]
    fn only_selected_classes_appear() {
        let p = generate(&opts(64, false, false, true, false)).unwrap().password;
        assert!(p.chars().all(|c| c.is_ascii_digit()), "{p}");
    }

    #[test]
    fn respects_length_limits() {
        assert_eq!(generate(&opts(8, true, false, false, false)).unwrap().password.len(), 8);
        assert_eq!(generate(&opts(128, true, false, false, false)).unwrap().password.len(), 128);
        assert!(matches!(generate(&opts(7, true, true, true, true)), Err(VaultError::Invalid(_))));
        assert!(matches!(generate(&opts(129, true, true, true, true)), Err(VaultError::Invalid(_))));
    }

    #[test]
    fn no_classes_is_error() {
        assert!(matches!(generate(&opts(20, false, false, false, false)), Err(VaultError::Invalid(_))));
    }

    #[test]
    fn exclude_similar_removes_confusable_chars() {
        let mut o = GeneratorOptions { length: 128, ..Default::default() };
        o.exclude_similar = true;
        for _ in 0..50 {
            let p = generate(&o).unwrap().password;
            assert!(!p.chars().any(|c| "Il1|O0o".contains(c)), "{p}");
        }
    }

    #[test]
    fn entropy_matches_alphabet() {
        // 26 + 26 + 10 + 26 símbolos = 88.
        let g = generate(&GeneratorOptions::default()).unwrap();
        assert!((g.entropy_bits - 20.0 * 88f64.log2()).abs() < 1e-9, "{}", g.entropy_bits);
        let g = generate(&opts(10, false, false, true, false)).unwrap();
        assert!((g.entropy_bits - 10.0 * 10f64.log2()).abs() < 1e-9);
    }

    #[test]
    fn digits_are_roughly_uniform() {
        let mut counts = [0u32; 10];
        for _ in 0..100 {
            for c in generate(&opts(100, false, false, true, false)).unwrap().password.chars() {
                counts[c.to_digit(10).unwrap() as usize] += 1;
            }
        }
        // 10 000 dígitos: cada uno debería salir ~1000 veces.
        assert!(counts.iter().all(|&n| (850..1150).contains(&n)), "{counts:?}");
    }

    #[test]
    fn two_passwords_differ() {
        let o = GeneratorOptions::default();
        assert_ne!(generate(&o).unwrap().password, generate(&o).unwrap().password);
    }
}
