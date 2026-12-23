//! Files for tests.

use std::path::Path;

use imgio::file::{self, FileFormat};
use imgio::{Format, Surface};

use crate::imagefile::{Image, write_png};

/// A 4 × 4 baseline JPEG of `#c86432`.
pub const JPEG: &[u8] = include_bytes!("../build/src/testdata/orange.jpg");

/// A PNG of `image`.
pub fn png(path: &Path, image: &Image) {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).unwrap();
    }
    write_png(path, image).unwrap();
}

/// An 8-bit gray (and alpha) PNG.
pub fn gray_png(path: &Path, w: u32, h: u32, value: u8, alpha: bool) {
    let (format, texel): (_, &[u8]) = if alpha {
        (Format::Rg8Unorm, &[value, 255])
    } else {
        (Format::R8Unorm, &[value])
    };
    let data = texel.repeat((w * h) as usize);
    let surface = Surface::new(format, w, h, &data).unwrap();
    std::fs::write(path, &file::encode(FileFormat::Png, &surface).unwrap()[..]).unwrap();
}

/// An RGB half-float OpenEXR file of one color.
pub fn exr(path: &Path, w: u32, h: u32, color: [f32; 3]) {
    let texel = color.map(|c| imgio::half::from_f32(c).to_le_bytes());
    let data = texel.concat().repeat((w * h) as usize);
    let surface = Surface::new(Format::Rgb16Float, w, h, &data).unwrap();
    std::fs::write(path, &file::encode(FileFormat::Exr, &surface).unwrap()[..]).unwrap();
}
