//! Cropping image sources and saving them over the file; see docs/features/crop.md.

use std::fs;
use std::path::{Path, PathBuf};

use imgio::Format;
use imgio::file::{self, FileFormat};

use crate::imagefile::decode_file;

/// A rectangle in pixels: left, top, width, height.
pub type Rect = [u32; 4];

fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

/// An image source the crop tool takes.
pub fn can_crop(path: &Path) -> bool {
    matches!(extension(path).as_str(), "png" | "tga" | "jpg" | "jpeg")
}

/// Saved as a PNG instead (there is no JPEG encoder).
pub fn is_jpeg(path: &Path) -> bool {
    matches!(extension(path).as_str(), "jpg" | "jpeg")
}

/// The image's width and height.
pub fn size(path: &Path) -> Result<[u32; 2], String> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    let (_, image) = decode_file(&bytes, &extension(path))?;
    Ok([image.width, image.height])
}

/// `bytes` (a file with `ext`) cropped to `rect`: a TGA as a TGA, anything else as a PNG, with
/// the pixels as stored.
pub fn crop_bytes(bytes: &[u8], ext: &str, rect: Rect) -> Result<Vec<u8>, String> {
    let error = |e: imgio::Error| e.to_string();
    let (format, image) = decode_file(bytes, ext)?;
    let [x, y, w, h] = rect;
    if w == 0 || h == 0 || x + w > image.width || y + h > image.height {
        return Err(format!(
            "{w} × {h} at {x}, {y} is not inside the {} × {} image",
            image.width, image.height
        ));
    }
    let cropped =
        imgio::resize::crop(&image.surface().map_err(error)?, x, y, w, h).map_err(error)?;
    let out = if format == FileFormat::Tga {
        FileFormat::Tga
    } else {
        FileFormat::Png
    };
    let surface = cropped.surface().map_err(error)?;
    match file::encode(out, &surface) {
        Ok(bytes) => Ok(bytes.to_vec()),
        // A pixel format the encoder does not store: as 8-bit RGBA.
        Err(_) => {
            let rgba =
                imgio::convert::convert_to_buffer(&surface, Format::Rgba8Unorm).map_err(error)?;
            let rgba = imgio::Surface::new(Format::Rgba8Unorm, w, h, &rgba).map_err(error)?;
            file::encode(out, &rgba).map(|b| b.to_vec()).map_err(error)
        }
    }
}

/// Writes `bytes` to `path` through a temporary file next to it, so a failure leaves the file.
fn replace(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let temporary = path.with_file_name(format!(".{name}.crop"));
    fs::write(&temporary, bytes)
        .and_then(|()| fs::rename(&temporary, path))
        .map_err(|e| {
            let _ = fs::remove_file(&temporary);
            format!("{}: {e}", path.display())
        })
}

/// Crops the file at `path` (inside `input`) to `rect` and saves it; a JPEG is renamed
/// `<name>.png` first, fixing paths in the project. Returns the file's path afterwards.
pub fn apply(
    input: &Path,
    root: Option<&Path>,
    path: &Path,
    rect: Rect,
) -> Result<PathBuf, String> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    let cropped = crop_bytes(&bytes, &extension(path), rect)?;
    if !is_jpeg(path) {
        replace(path, &cropped)?;
        return Ok(path.to_path_buf());
    }
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let target = crate::fileops::rename(input, root, path, &format!("{stem}.png"))?;
    if let Err(e) = replace(&target, &cropped) {
        let _ = crate::fileops::rename(input, root, &target, &name);
        return Err(e);
    }
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::imagefile::{Channels, Image, decode, encode_png};
    use crate::testing::JPEG;

    fn pixel(image: &Image, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * image.width + x) * 4) as usize;
        image.pixels[i..i + 4].try_into().unwrap()
    }

    fn sample() -> Image {
        Image::from_fn(5, 4, |x, y| [x as u8 * 40, y as u8 * 60, 9, 100 + x as u8])
    }

    #[test]
    fn png_keeps_its_pixels() {
        let image = sample();
        let out = crop_bytes(&encode_png(&image).unwrap(), "png", [1, 2, 3, 2]).unwrap();
        let (back, channels) = decode(&out, "png").unwrap();
        assert_eq!(channels, Channels::Rgba);
        assert_eq!(
            back,
            Image::from_fn(3, 2, |x, y| pixel(&image, x + 1, y + 2))
        );
    }

    #[test]
    fn sixteen_bit_gray_stays_sixteen_bit() {
        let pixels: Vec<u8> = (0u16..12).flat_map(|v| (v * 5000).to_le_bytes()).collect();
        let surface = imgio::Surface::new(Format::R16Unorm, 4, 3, &pixels).unwrap();
        let png = file::encode(FileFormat::Png, &surface).unwrap();
        let out = crop_bytes(&png, "png", [1, 1, 2, 2]).unwrap();
        let (_, image) = decode_file(&out, "png").unwrap();
        assert_eq!(image.format, Format::R16Unorm);
        let values: Vec<u16> = image
            .data
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| u16::from_le_bytes(*b))
            .collect();
        assert_eq!(values, [25000, 30000, 45000, 50000]);
    }

    #[test]
    fn tga_stays_tga_and_jpeg_becomes_png() {
        let image = sample();
        let surface =
            imgio::Surface::new(Format::Rgba8Unorm, image.width, image.height, &image.pixels)
                .unwrap();
        let tga = file::encode(FileFormat::Tga, &surface).unwrap();
        let out = crop_bytes(&tga, "tga", [0, 0, 2, 4]).unwrap();
        let (format, cropped) = decode_file(&out, "tga").unwrap();
        assert_eq!(
            (format, cropped.width, cropped.height),
            (FileFormat::Tga, 2, 4)
        );
        assert_eq!(
            decode(&out, "tga").unwrap().0,
            Image::from_fn(2, 4, |x, y| pixel(&image, x, y))
        );

        let (whole, _) = decode(JPEG, "jpg").unwrap();
        let out = crop_bytes(JPEG, "jpg", [1, 1, 2, 2]).unwrap();
        assert_eq!(file_format_of(&out), FileFormat::Png);
        let (back, _) = decode(&out, "png").unwrap();
        assert_eq!(
            back,
            Image::from_fn(2, 2, |x, y| pixel(&whole, x + 1, y + 1))
        );
    }

    fn file_format_of(bytes: &[u8]) -> FileFormat {
        crate::imagefile::file_format(bytes, "").unwrap()
    }

    #[test]
    fn outside_the_image_fails() {
        let png = encode_png(&sample()).unwrap();
        assert!(crop_bytes(&png, "png", [4, 0, 2, 1]).is_err());
        assert!(crop_bytes(&png, "png", [0, 0, 0, 1]).is_err());
    }

    #[test]
    fn applying_writes_the_file_and_renames_a_jpeg() {
        let dir = std::env::temp_dir().join(format!("assetc-crop-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let input = dir.join("input");
        fs::create_dir_all(&input).unwrap();
        let png = input.join("a.png");
        fs::write(&png, encode_png(&sample()).unwrap()).unwrap();
        assert_eq!(apply(&input, None, &png, [0, 0, 2, 2]).unwrap(), png);
        assert_eq!(size(&png).unwrap(), [2, 2]);

        let jpg = input.join("b.jpg");
        fs::write(&jpg, JPEG).unwrap();
        fs::write(input.join("b.jpg.amod"), "").unwrap();
        let target = apply(&input, None, &jpg, [0, 0, 3, 3]).unwrap();
        assert_eq!(target, input.join("b.png"));
        assert!(!jpg.exists() && input.join("b.png.amod").exists());
        assert_eq!(file_format_of(&fs::read(&target).unwrap()), FileFormat::Png);
        assert_eq!(size(&target).unwrap(), [3, 3]);

        // A taken name: nothing changes.
        let c = input.join("c.jpg");
        fs::write(&c, JPEG).unwrap();
        fs::write(input.join("c.png"), "taken").unwrap();
        assert!(apply(&input, None, &c, [0, 0, 1, 1]).is_err());
        assert_eq!(fs::read(&c).unwrap(), JPEG);
        let _ = fs::remove_dir_all(&dir);
    }
}
