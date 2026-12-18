use std::fs;
use std::path::PathBuf;

fn main() {
    // Keep a valid Windows application icon available to tauri-build even in
    // clean CI checkouts. The generated 32x32 icon is a simple audit shield.
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let icon_dir = manifest_dir.join("icons");
    let icon_path = icon_dir.join("icon.ico");
    let png_path = icon_dir.join("icon.png");

    fs::create_dir_all(&icon_dir).expect("create Tauri icon directory");
    if !icon_path.exists() {
        fs::write(&icon_path, make_icon()).expect("write fallback Windows icon");
    }
    // Tauri's context macro also resolves a PNG window icon on Unix runners.
    // Keep it generated from source so clean checkouts do not depend on an
    // untracked/local asset.
    if !png_path.exists() {
        const PNG: &[u8] = &[0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x20, 0x00, 0x00, 0x00, 0x20, 0x08, 0x06, 0x00, 0x00, 0x00, 0x73, 0x7a, 0x7a, 0xf4, 0x00, 0x00, 0x00, 0x53, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0xed, 0xd7, 0xb1, 0x09, 0x00, 0x20, 0x10, 0x04, 0xc1, 0x6b, 0xc8, 0xc2, 0x6c, 0xc9, 0x3e, 0x45, 0x30, 0x51, 0x0c, 0x04, 0xe3, 0xf7, 0x51, 0x1e, 0x36, 0xb8, 0x78, 0x27, 0x3d, 0xd5, 0xd6, 0xc7, 0xcf, 0x09, 0x00, 0x80, 0xf0, 0x80, 0x94, 0xcb, 0x3f, 0xc0, 0x8a, 0xef, 0x3d, 0x07, 0x9c, 0xf1, 0x1b, 0x84, 0xbc, 0xe2, 0x56, 0x84, 0x3c, 0xe3, 0x16, 0x84, 0xac, 0x11, 0xcb, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xe2, 0x00, 0x38, 0x26, 0x2f, 0x37, 0x01, 0x68, 0x25, 0xc4, 0x67, 0x40, 0x92, 0x45, 0x37, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82];
        fs::write(&png_path, PNG).expect("write fallback PNG icon");
    }

    println!("cargo:rerun-if-changed=tauri.conf.json");
    println!("cargo:rerun-if-changed=icons/icon.ico");
    println!("cargo:rerun-if-changed=icons/icon.png");
    tauri_build::build()
}

fn make_icon() -> Vec<u8> {
    const SIZE: usize = 32;
    let mut pixels = Vec::with_capacity(SIZE * SIZE * 4);

    // ICO DIB pixels are stored bottom-up in BGRA order.
    for y in (0..SIZE).rev() {
        for x in 0..SIZE {
            let nx = x as f32 / (SIZE - 1) as f32;
            let ny = y as f32 / (SIZE - 1) as f32;
            let shield = (x >= 5 && x <= 26 && y >= 3 && y <= 25)
                && (y <= 20 || (x as isize - 16).abs() <= (25 - y) as isize);
            let (r, g, b) = if shield {
                let edge = x == 5 || x == 26 || y == 3;
                if edge { (28, 55, 91) } else { (45, 105, 154) }
            } else {
                let _ = (nx, ny);
                (245, 247, 250)
            };
            pixels.extend_from_slice(&[b, g, r, 255]);
        }
    }

    let mask = vec![0u8; SIZE * 4];
    let image_size = pixels.len() + mask.len();
    let mut dib = Vec::with_capacity(40 + image_size);
    dib.extend_from_slice(&40u32.to_le_bytes());
    dib.extend_from_slice(&(SIZE as i32).to_le_bytes());
    dib.extend_from_slice(&((SIZE * 2) as i32).to_le_bytes());
    dib.extend_from_slice(&1u16.to_le_bytes());
    dib.extend_from_slice(&32u16.to_le_bytes());
    dib.extend_from_slice(&0u32.to_le_bytes());
    dib.extend_from_slice(&(image_size as u32).to_le_bytes());
    dib.extend_from_slice(&0i32.to_le_bytes());
    dib.extend_from_slice(&0i32.to_le_bytes());
    dib.extend_from_slice(&0u32.to_le_bytes());
    dib.extend_from_slice(&0u32.to_le_bytes());
    dib.extend_from_slice(&pixels);
    dib.extend_from_slice(&mask);

    let mut ico = Vec::with_capacity(22 + dib.len());
    ico.extend_from_slice(&0u16.to_le_bytes());
    ico.extend_from_slice(&1u16.to_le_bytes());
    ico.extend_from_slice(&1u16.to_le_bytes());
    ico.push(SIZE as u8);
    ico.push(SIZE as u8);
    ico.push(0);
    ico.push(0);
    ico.extend_from_slice(&1u16.to_le_bytes());
    ico.extend_from_slice(&32u16.to_le_bytes());
    ico.extend_from_slice(&(dib.len() as u32).to_le_bytes());
    ico.extend_from_slice(&22u32.to_le_bytes());
    ico.extend_from_slice(&dib);
    ico
}
