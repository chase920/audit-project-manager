use std::fs;
use std::path::PathBuf;

fn main() {
    // Keep a valid Windows application icon available to tauri-build even in
    // clean CI checkouts. The generated 32x32 icon is a simple audit shield.
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let icon_dir = manifest_dir.join("icons");
    let icon_path = icon_dir.join("icon.ico");

    if !icon_path.exists() {
        fs::create_dir_all(&icon_dir).expect("create Tauri icon directory");
        fs::write(&icon_path, make_icon()).expect("write fallback Windows icon");
    }

    println!("cargo:rerun-if-changed=tauri.conf.json");
    println!("cargo:rerun-if-changed=icons/icon.ico");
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
