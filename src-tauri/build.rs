//! 构建脚本：还原 Tauri 运行所需的 PNG 图标后执行 tauri-build。
//!
//! Tauri 在 Unix 目标编译 `generate_context!` 时强制读取 `icons/icon.png`，
//! 而仓库以文本基线保存图标（`*.png.b64`），避免二进制文件在部分同步通道中
//! 损坏。构建前把缺失或过期的 PNG 从 .b64 解码到 `icons/` 下。

use std::fs;
use std::path::Path;

const ICONS: &[&str] = &[
    "icon.png",
    "32x32.png",
    "128x128.png",
    "256x256.png",
    "512x512.png",
    "app-icon.png",
];

fn decode_base64(input: &str) -> Vec<u8> {
    fn value(byte: u8) -> Option<u8> {
        match byte {
            b'A'..=b'Z' => Some(byte - b'A'),
            b'a'..=b'z' => Some(byte - b'a' + 26),
            b'0'..=b'9' => Some(byte - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let mut output = Vec::with_capacity(input.len() * 3 / 4);
    let mut buffer: u32 = 0;
    let mut bits: u32 = 0;
    for byte in input.bytes() {
        if let Some(v) = value(byte) {
            buffer = (buffer << 6) | v as u32;
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                output.push((buffer >> bits) as u8);
                buffer &= (1 << bits) - 1;
            }
        }
    }
    output
}

fn restore_icons() {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".into());
    let icons_dir = Path::new(&manifest_dir).join("icons");
    for name in ICONS {
        let b64_path = icons_dir.join(format!("{name}.b64"));
        let png_path = icons_dir.join(name);
        let Ok(encoded) = fs::read_to_string(&b64_path) else {
            continue;
        };
        let bytes = decode_base64(&encoded);
        let up_to_date = fs::metadata(&png_path)
            .map(|meta| meta.len() == bytes.len() as u64)
            .unwrap_or(false)
            && fs::read(&png_path)
                .map(|existing| existing == bytes)
                .unwrap_or(false);
        if !up_to_date {
            let _ = fs::write(&png_path, &bytes);
        }
        println!("cargo:rerun-if-changed={}", b64_path.display());
    }
}

fn main() {
    restore_icons();
    tauri_build::build()
}
