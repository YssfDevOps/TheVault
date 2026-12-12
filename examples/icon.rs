//! Genera los iconos de la app a partir de `assets/icon.svg`:
//! `cargo run --example icon` → assets/icon.ico, icon-32.png, icon-128.png
//! (y `-- <carpeta>` además escribe PNG grandes para revisarlo).
use resvg::{tiny_skia, usvg};

fn render(tree: &usvg::Tree, size: u32) -> Vec<u8> {
    let mut pixmap = tiny_skia::Pixmap::new(size, size).unwrap();
    let scale = size as f32 / tree.size().width();
    resvg::render(tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    pixmap.encode_png().unwrap()
}

fn main() {
    let svg = std::fs::read("assets/icon.svg").unwrap();
    let tree = usvg::Tree::from_data(&svg, &usvg::Options::default()).unwrap();

    // ICO con imágenes PNG dentro (Windows Vista en adelante).
    let sizes = [16u32, 20, 24, 32, 40, 48, 64, 128, 256];
    let images: Vec<Vec<u8>> = sizes.iter().map(|&s| render(&tree, s)).collect();
    let mut ico = Vec::new();
    ico.extend([0, 0, 1, 0]);
    ico.extend((sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (size, png) in sizes.iter().zip(&images) {
        let dim = if *size >= 256 { 0 } else { *size as u8 };
        ico.extend([dim, dim, 0, 0]);
        ico.extend(1u16.to_le_bytes());
        ico.extend(32u16.to_le_bytes());
        ico.extend((png.len() as u32).to_le_bytes());
        ico.extend(offset.to_le_bytes());
        offset += png.len() as u32;
    }
    for png in &images {
        ico.extend(png);
    }
    std::fs::write("assets/icon.ico", ico).unwrap();
    std::fs::write("assets/icon-32.png", render(&tree, 32)).unwrap();
    std::fs::write("assets/icon-128.png", render(&tree, 128)).unwrap();

    if let Some(dir) = std::env::args().nth(1) {
        std::fs::create_dir_all(&dir).unwrap();
        for s in [16, 24, 32, 48, 512] {
            std::fs::write(format!("{dir}/icon-{s}.png"), render(&tree, s)).unwrap();
        }
    }
    println!("ok");
}
