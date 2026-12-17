use fast_image_resize::images::Image;
use fast_image_resize::{PixelType, Resizer};
use lorena_common::LorenaPaths;
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

const THUMB_MAX_W: u32 = 320;
const THUMB_MAX_H: u32 = 200;

/// Genera o reutiliza una miniatura JPEG en `~/.cache/eamm-shell/wp-thumbs/` usando SIMD `fast_image_resize`.
pub fn ensure_thumbnail(paths: &LorenaPaths, img_path: &Path, mtime: u64, size: u64) -> Option<PathBuf> {
    let thumbs_dir = paths.wp_thumbs_dir();
    let _ = fs::create_dir_all(&thumbs_dir);

    let mut hasher = DefaultHasher::new();
    img_path.hash(&mut hasher);
    mtime.hash(&mut hasher);
    size.hash(&mut hasher);
    let key = format!("{:016x}.jpg", hasher.finish());
    let dest = thumbs_dir.join(key);

    if dest.is_file() {
        return Some(dest);
    }

    let dyn_img = image::open(img_path).ok()?;
    let rgb = dyn_img.to_rgb8();
    let (src_w, src_h) = rgb.dimensions();
    if src_w == 0 || src_h == 0 {
        return None;
    }

    let scale_w = THUMB_MAX_W as f64 / src_w as f64;
    let scale_h = THUMB_MAX_H as f64 / src_h as f64;
    let scale = scale_w.min(scale_h).min(1.0);
    let dst_w = ((src_w as f64 * scale).round() as u32).max(1);
    let dst_h = ((src_h as f64 * scale).round() as u32).max(1);

    let src_image = Image::from_vec_u8(src_w, src_h, rgb.into_raw(), PixelType::U8x3).ok()?;
    let mut dst_image = Image::new(dst_w, dst_h, PixelType::U8x3);
    let mut resizer = Resizer::new();
    resizer.resize(&src_image, &mut dst_image, None).ok()?;

    let out_buf = image::RgbImage::from_raw(dst_w, dst_h, dst_image.into_vec())?;
    let tmp = dest.with_extension("jpg.tmp");
    if out_buf.save_with_format(&tmp, image::ImageFormat::Jpeg).is_ok() {
        let _ = fs::rename(&tmp, &dest);
        return Some(dest);
    }
    let _ = fs::remove_file(&tmp);
    None
}
