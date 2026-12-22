//! 选择、拖放、命令行都先走同一个文件白名单。读取有上限，检查和解码使用同一份数据。
use crate::tr;
use image::{ImageDecoder, ImageFormat, ImageReader, RgbImage};
use std::{
    fs::File,
    io::{Cursor, Read},
    path::Path,
};
pub const EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "webp", "bmp", "gif"];
pub const MAX_BYTES: u64 = 64 * 1024 * 1024;
fn validate(name: &Path) -> Result<ImageFormat, String> {
    let ext = name.extension().and_then(|s| s.to_str()).unwrap_or("");
    if !EXTENSIONS.iter().any(|s| ext.eq_ignore_ascii_case(s)) {
        return Err(tr(
            "仅限 PNG / JPG / JPEG / WebP / BMP / GIF",
            "Choose a PNG, JPG, JPEG, WebP, BMP or GIF file.",
        )
        .into());
    }
    ImageFormat::from_extension(ext)
        .ok_or_else(|| tr("不支持的图片格式", "Unsupported image format.").into())
}
pub fn load(path: &Path) -> Result<RgbImage, String> {
    let expected = validate(path)?;
    let file = File::open(path).map_err(|_| tr("无法打开图片", "Could not open the image."))?;
    let info = file
        .metadata()
        .map_err(|_| tr("无法读取文件信息", "Could not read file details."))?;
    if !info.is_file() {
        return Err(tr("请选择普通图片文件", "Choose a regular image file.").into());
    }
    if info.len() > MAX_BYTES {
        return Err(tr("图片超过 64 MiB", "Image exceeds 64 MiB.").into());
    }
    let mut bytes = Vec::with_capacity(info.len() as usize);
    file.take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| tr("读取图片失败", "Could not read the image."))?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(tr("图片超过 64 MiB", "Image exceeds 64 MiB.").into());
    }
    if image::guess_format(&bytes).ok() != Some(expected) {
        return Err(tr(
            "文件内容与扩展名不符",
            "The file contents do not match the extension.",
        )
        .into());
    }
    let mut reader = ImageReader::with_format(Cursor::new(bytes), expected);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(32768);
    limits.max_image_height = Some(32768);
    limits.max_alloc = Some(512 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader
        .into_decoder()
        .map_err(|_| tr("图片损坏或尺寸超限", "The image is damaged or too large."))?;

    let (w, h) = decoder.dimensions();
    if w == 0 || h == 0 || w as u64 * h as u64 > 64000000 {
        return Err(tr(
            "请选择 6400 万像素以内的图片",
            "Choose an image with at most 64 million pixels.",
        )
        .into());
    }
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut src = image::DynamicImage::from_decoder(decoder)
        .map_err(|_| tr("图片解码失败", "Could not decode the image."))?;
    src.apply_orientation(orientation);
    if src.color().has_alpha() {
        let buf = src.into_rgba8();
        Ok(RgbImage::from_fn(buf.width(), buf.height(), |x, y| {
            let [r, g, b, a] = buf.get_pixel(x, y).0;
            image::Rgb([r, g, b].map(|c| 255 - (((255 - c) as u16 * a as u16 + 127) / 255) as u8))
        }))
    } else {
        Ok(src.into_rgb8())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn formats() {
        let root = std::env::var_os("PIXEL_TEST")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let dir = root.join(format!("pixel-inputs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let img = RgbImage::from_pixel(28, 35, image::Rgb([12, 58, 200]));
        for ext in ["PNG", "jpg", "jPeG", "bmp", "webp", "gif"] {
            let path = dir.join(format!("输入图.{ext}"));
            img.save(&path).unwrap();
            assert_eq!(load(&path).unwrap().dimensions(), (28, 35));
        }
        let png = std::fs::read(dir.join("输入图.PNG")).unwrap();
        for (file, data) in [
            ("bad.gif", &png[..]),
            ("bad.jpg", &png[..]),
            ("bad.txt", &png[..]),
            ("bad.png.exe", &png[..]),
            ("bad.png", b"not an image"),
            ("bad2.png", &png[..12]),
            ("bad3.png", &[][..]),
        ] {
            let path = dir.join(file);
            std::fs::write(&path, data).unwrap();
            assert!(load(&path).is_err());
        }
        let path = dir.join("big.png");
        File::create(&path).unwrap().set_len(MAX_BYTES + 1).unwrap();
        assert!(load(&path).unwrap_err().contains("64 MiB"));
    }
}
