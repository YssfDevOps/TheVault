//! Generador de contraseñas con el generador aleatorio del sistema operativo.
use serde::{Deserialize, Serialize};

use crate::model::VaultError;

pub const MIN_LENGTH: u8 = 8;
pub const MAX_LENGTH: u8 = 128;
pub const MIN_WORDS: u8 = 3;
pub const MAX_WORDS: u8 = 10;
pub const MIN_PIN: u8 = 4;
pub const MAX_PIN: u8 = 12;

/// Tipo de contraseña.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Mode {
    /// Caracteres al azar: la más fuerte por longitud.
    #[default]
    Random,
    /// Palabras inventadas que se pueden pronunciar: Tirula-Bakemo-Sorine7.
    Memorable,
    /// Solo cifras.
    Pin,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneratorOptions {
    pub mode: Mode,
    pub length: u8,
    pub upper: bool,
    pub lower: bool,
    pub digits: bool,
    pub symbols: bool,
    /// Quita caracteres que se confunden al leerlos: I l 1 | O 0 o.
    pub exclude_similar: bool,
    pub words: u8,
    pub separator: char,
    pub capitalize: bool,
    /// Añade una cifra al final de una de las palabras.
    pub number: bool,
    pub pin_length: u8,
}

impl Default for GeneratorOptions {
    fn default() -> Self {
        Self {
            mode: Mode::Random,
            length: 20,
            upper: true,
            lower: true,
            digits: true,
            symbols: true,
            exclude_similar: false,
            words: 4,
            separator: '-',
            capitalize: true,
            number: true,
            pin_length: 6,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Generated {
    pub password: String,
    /// Bits de entropía de la forma en que se generó (no de la contraseña concreta).
    pub entropy_bits: f64,
}

const UPPER: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const LOWER: &str = "abcdefghijklmnopqrstuvwxyz";
const DIGITS: &str = "0123456789";
// Sin comillas, espacios, barra invertida ni acento grave: dan problemas al pegar en consolas.
const SYMBOLS: &str = "!@#$%^&*()-_=+[]{};:,.<>?/";
const SIMILAR: &str = "Il1|O0o";
// Sílabas consonante + vocal. Sin q, w, x, y ni ñ: se escriben igual en cualquier teclado.
const CONSONANTS: &[u8] = b"bcdfghjklmnprstvz";
const VOWELS: &[u8] = b"aeiou";
const SYLLABLES_PER_WORD: u32 = 3;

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

fn out_of_range(what: &str, min: u8, max: u8) -> VaultError {
    VaultError::Invalid(format!("{what} debe estar entre {min} y {max}"))
}

pub fn generate(opts: &GeneratorOptions) -> Result<Generated, VaultError> {
    match opts.mode {
        Mode::Random => random(opts),
        Mode::Memorable => memorable(opts),
        Mode::Pin => pin(opts),
    }
}

fn random(opts: &GeneratorOptions) -> Result<Generated, VaultError> {
    if !(MIN_LENGTH..=MAX_LENGTH).contains(&opts.length) {
        return Err(out_of_range("La longitud", MIN_LENGTH, MAX_LENGTH));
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

fn memorable(opts: &GeneratorOptions) -> Result<Generated, VaultError> {
    if !(MIN_WORDS..=MAX_WORDS).contains(&opts.words) {
        return Err(out_of_range("El número de palabras", MIN_WORDS, MAX_WORDS));
    }
    let words = usize::from(opts.words);
    let mut list: Vec<String> = Vec::with_capacity(words);
    for _ in 0..words {
        let mut word = String::with_capacity(8);
        for _ in 0..SYLLABLES_PER_WORD {
            word.push(char::from(CONSONANTS[uniform(CONSONANTS.len())?]));
            word.push(char::from(VOWELS[uniform(VOWELS.len())?]));
        }
        if opts.capitalize {
            word[..1].make_ascii_uppercase();
        }
        list.push(word);
    }
    let syllables = (CONSONANTS.len() * VOWELS.len()) as f64;
    let mut bits = f64::from(opts.words) * f64::from(SYLLABLES_PER_WORD) * syllables.log2();
    if opts.number {
        let at = uniform(words)?;
        list[at].push(char::from(b'0' + uniform(10)? as u8));
        bits += 10f64.log2() + (words as f64).log2();
    }
    let password = list.join(&opts.separator.to_string());
    for w in &mut list {
        zeroize::Zeroize::zeroize(w);
    }
    Ok(Generated { password, entropy_bits: bits })
}

fn pin(opts: &GeneratorOptions) -> Result<Generated, VaultError> {
    if !(MIN_PIN..=MAX_PIN).contains(&opts.pin_length) {
        return Err(out_of_range("La longitud del PIN", MIN_PIN, MAX_PIN));
    }
    let mut password = String::with_capacity(opts.pin_length.into());
    for _ in 0..opts.pin_length {
        password.push(char::from(b'0' + uniform(10)? as u8));
    }
    Ok(Generated { password, entropy_bits: f64::from(opts.pin_length) * 10f64.log2() })
}

/// Fuerza aproximada de una contraseña que ya existe: longitud × log2(alfabeto que usa).
/// No detecta palabras de diccionario, así que es un techo, no una garantía.
pub fn estimate_bits(password: &str) -> f64 {
    let has = |f: fn(&char) -> bool| password.chars().any(|c| f(&c));
    let mut pool = 0u32;
    if has(char::is_ascii_lowercase) {
        pool += 26;
    }
    if has(char::is_ascii_uppercase) {
        pool += 26;
    }
    if has(char::is_ascii_digit) {
        pool += 10;
    }
    if has(|c| !c.is_ascii_alphanumeric()) {
        pool += 33;
    }
    // Repetir el mismo carácter no suma: "aaaaaaaa" no es una contraseña de 8 letras al azar.
    let mut distinct: Vec<char> = password.chars().collect();
    distinct.sort_unstable();
    distinct.dedup();
    let length = password.chars().count().min(distinct.len() * 3);
    if pool == 0 {
        0.0
    } else {
        length as f64 * f64::from(pool).log2()
    }
}

/// Tipo de cada carácter, para colorearlo: 0 letra, 1 cifra, 2 símbolo.
pub fn char_class(c: char) -> i32 {
    if c.is_ascii_digit() {
        1
    } else if c.is_alphabetic() {
        0
    } else {
        2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts(length: u8, upper: bool, lower: bool, digits: bool, symbols: bool) -> GeneratorOptions {
        GeneratorOptions { length, upper, lower, digits, symbols, ..Default::default() }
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

#[cfg(test)]
mod mode_tests {
    use super::*;

    #[test]
    fn memorable_has_the_requested_shape() {
        let o = GeneratorOptions { mode: Mode::Memorable, ..Default::default() };
        for _ in 0..200 {
            let g = generate(&o).unwrap();
            let words: Vec<&str> = g.password.split('-').collect();
            assert_eq!(words.len(), 4, "{}", g.password);
            assert!(words.iter().all(|w| w.chars().next().unwrap().is_ascii_uppercase()), "{}", g.password);
            assert_eq!(g.password.chars().filter(char::is_ascii_digit).count(), 1, "{}", g.password);
            assert!(words.iter().all(|w| (6..=7).contains(&w.len())), "{}", g.password);
        }
        // 4 palabras de 3 sílabas de 85 posibles, más la cifra y su posición: unos 82 bits.
        let bits = generate(&o).unwrap().entropy_bits;
        assert!((82.0..82.5).contains(&bits), "{bits}");
    }

    #[test]
    fn memorable_options() {
        let o = GeneratorOptions {
            mode: Mode::Memorable,
            words: 6,
            separator: '.',
            capitalize: false,
            number: false,
            ..Default::default()
        };
        let p = generate(&o).unwrap().password;
        assert_eq!(p.split('.').count(), 6, "{p}");
        assert!(p.chars().all(|c| c.is_ascii_lowercase() || c == '.'), "{p}");
        assert!(generate(&GeneratorOptions { words: 2, ..o.clone() }).is_err());
        assert!(generate(&GeneratorOptions { words: 11, ..o }).is_err());
    }

    #[test]
    fn pin_is_only_digits() {
        let o = GeneratorOptions { mode: Mode::Pin, pin_length: 8, ..Default::default() };
        let g = generate(&o).unwrap();
        assert!(g.password.len() == 8 && g.password.chars().all(|c| c.is_ascii_digit()));
        assert!((g.entropy_bits - 8.0 * 10f64.log2()).abs() < 1e-9);
        assert!(generate(&GeneratorOptions { pin_length: 3, ..o.clone() }).is_err());
        assert!(generate(&GeneratorOptions { pin_length: 13, ..o }).is_err());
    }

    #[test]
    fn estimate_rewards_length_and_variety() {
        assert_eq!(estimate_bits(""), 0.0);
        assert!(estimate_bits("123456") < 25.0);
        assert!(estimate_bits("aaaaaaaaaaaaaaaaaaaa") < estimate_bits("kq7Rm2xP"));
        assert!(estimate_bits("vR8#qM2!kZp$7wT@xL4n") > 120.0);
    }

    #[test]
    fn classes_for_coloring() {
        assert_eq!(["a", "Z", "7", "#", "-"].map(|s| char_class(s.chars().next().unwrap())), [0, 0, 1, 2, 2]);
    }
}
