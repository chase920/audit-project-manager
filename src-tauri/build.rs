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
    if !png_path.exists() {
        fs::write(&png_path, make_png_icon()).expect("write fallback cross-platform PNG icon");
    }

    println!("cargo:rerun-if-changed=tauri.conf.json");
    println!("cargo:rerun-if-changed=icons/icon.ico");
    println!("cargo:rerun-if-changed=icons/icon.png");
    for name in ["32x32.png", "128x128.png", "256x256.png", "512x512.png"] {
        println!("cargo:rerun-if-changed=icons/{name}");
    }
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


// Generate a small standards-compliant RGBA PNG using only the Rust standard
// library. Tauri's Linux context generation expects icon.png even when the
// bundle configuration selects the Windows ICO resource.
fn make_png_icon() -> Vec<u8> {
    const SIZE: usize = 32;
    let mut raw = Vec::with_capacity(SIZE * (1 + SIZE * 4));
    for y in 0..SIZE {
        raw.push(0); // PNG filter: None
        for x in 0..SIZE {
            let shield = (5..=26).contains(&x)
                && (3..=25).contains(&y)
                && (y <= 20 || (x as isize - 16).abs() <= (25 - y) as isize);
            let (r, g, b) = if shield {
                let edge = x == 5 || x == 26 || y == 3;
                if edge { (28, 55, 91) } else { (45, 105, 154) }
            } else {
                (245, 247, 250)
            };
            raw.extend_from_slice(&[r, g, b, 255]);
        }
    }

    let mut zlib = vec![0x78, 0x01]; // zlib header, fastest/no compression
    let length = raw.len() as u16;
    zlib.push(0x01); // final, uncompressed DEFLATE block
    zlib.extend_from_slice(&length.to_le_bytes());
    zlib.extend_from_slice(&(!length).to_le_bytes());
    zlib.extend_from_slice(&raw);
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&(SIZE as u32).to_be_bytes());
    ihdr.extend_from_slice(&(SIZE as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA
    append_png_chunk(&mut png, b"IHDR", &ihdr);
    append_png_chunk(&mut png, b"IDAT", &zlib);
    append_png_chunk(&mut png, b"IEND", &[]);
    png
}

fn append_png_chunk(output: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    output.extend_from_slice(&(data.len() as u32).to_be_bytes());
    output.extend_from_slice(kind);
    output.extend_from_slice(data);
    let mut crc_input = Vec::with_capacity(kind.len() + data.len());
    crc_input.extend_from_slice(kind);
    crc_input.extend_from_slice(data);
    output.extend_from_slice(&crc32(&crc_input).to_be_bytes());
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0_u32;
    for byte in bytes {
        crc ^= *byte as u32;
        for _ in 0..8 {
            crc = if crc & 1 == 1 { (crc >> 1) ^ 0xedb8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

fn adler32(bytes: &[u8]) -> u32 {
    const MOD: u32 = 65_521;
    let mut a = 1_u32;
    let mut b = 0_u32;
    for byte in bytes {
        a = (a + *byte as u32) % MOD;
        b = (b + a) % MOD;
    }
    (b << 16) | a
}
