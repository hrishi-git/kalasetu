use super::{Cursor, Engine, Result, STANDARD};
use image::{DynamicImage, ImageFormat};
use std::{
    collections::VecDeque,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::SystemTime,
};
const FAIL: &str = "Preview unavailable";
type Entry = (PathBuf, SystemTime, u64, String);
// Serialize memory-heavy decodes across every view, including history and conflicts.
static CACHE: Mutex<VecDeque<Entry>> = Mutex::new(VecDeque::new());

pub fn decode(root: &Path, path: &str, small: bool) -> Result<String> {
    let root = root.canonicalize().map_err(|_| FAIL)?;
    let source = root.join(path).canonicalize().map_err(|_| FAIL)?;
    let meta = source.metadata().map_err(|_| FAIL)?;
    if !source.starts_with(&root) || !meta.is_file() || meta.len() > 64 * 1024 * 1024 {
        return Err(FAIL.into());
    }
    let modified = meta.modified().map_err(|_| FAIL)?;
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if small {
        if let Some(index) = cache
            .iter()
            .position(|v| v.0 == source && v.1 == modified && v.2 == meta.len())
        {
            let found = cache.remove(index).unwrap();
            let data = found.3.clone();
            cache.push_back(found);
            return Ok(data);
        }
    }
    let size = if small { 256 } else { 1200 };
    let ext = source
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let bitmap = match ext.as_str() {
        "svg" => svg(&source, size)?,
        "psd" => psd(&fs::read(&source).map_err(|_| FAIL)?).ok_or(FAIL)?,
        _ => {
            let mut reader = image::ImageReader::open(&source)
                .map_err(|_| FAIL)?
                .with_guessed_format()
                .map_err(|_| FAIL)?;
            if ext == "tga" {
                reader.set_format(ImageFormat::Tga);
            }
            let mut limits = image::Limits::default();
            limits.max_image_width = Some(16000);
            limits.max_image_height = Some(16000);
            limits.max_alloc = Some(192 * 1024 * 1024);
            reader.limits(limits);
            let decoder = reader.into_decoder().map_err(|_| FAIL)?;
            use image::ImageDecoder;
            if decoder.total_bytes() > 192 * 1024 * 1024 {
                return Err(FAIL.into());
            }
            DynamicImage::from_decoder(decoder).map_err(|_| FAIL)?
        }
    };
    let mut bytes = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(bitmap.thumbnail(size, size).into_rgba8())
        .write_to(&mut bytes, ImageFormat::Png)
        .map_err(|_| FAIL)?;
    let data = format!(
        "data:image/png;base64,{}",
        STANDARD.encode(bytes.into_inner())
    );
    if small {
        cache.push_back((source, modified, meta.len(), data.clone()));
        while cache.len() > 160 || cache.iter().map(|e| e.3.len()).sum::<usize>() > 24 * 1024 * 1024
        {
            cache.pop_front();
        }
    }
    Ok(data)
}

fn svg(path: &Path, size: u32) -> Result<DynamicImage> {
    use resvg::{tiny_skia, usvg};
    if path.metadata().map_err(|_| FAIL)?.len() > 2 * 1024 * 1024 {
        return Err(FAIL.into());
    }
    let xml = fs::read_to_string(path).map_err(|_| FAIL)?;
    let mut options = usvg::Options::default();
    options.image_href_resolver.resolve_data = Box::new(|_, _, _| None);
    options.image_href_resolver.resolve_string = Box::new(|_, _| None);
    let tree = usvg::Tree::from_str(&xml, &options).map_err(|_| FAIL)?;
    let scale = size as f32 / tree.size().width().max(tree.size().height());
    let w = (tree.size().width() * scale).round().max(1.) as u32;
    let h = (tree.size().height() * scale).round().max(1.) as u32;
    let mut pix = tiny_skia::Pixmap::new(w, h).ok_or(FAIL)?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pix.as_mut(),
    );
    let pixels = pix
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect();
    Ok(DynamicImage::ImageRgba8(
        image::RgbaImage::from_raw(w, h, pixels).ok_or(FAIL)?,
    ))
}

// Read the embedded flattened RGB composite only. Skip all resources and layer data.
fn psd(mut data: &[u8]) -> Option<DynamicImage> {
    fn take<'a>(data: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
        let (a, b) = data.split_at_checked(n)?;
        *data = b;
        Some(a)
    }
    fn short(data: &mut &[u8]) -> Option<usize> {
        Some(u16::from_be_bytes(take(data, 2)?.try_into().ok()?) as usize)
    }
    fn long(data: &mut &[u8]) -> Option<usize> {
        Some(u32::from_be_bytes(take(data, 4)?.try_into().ok()?) as usize)
    }
    if take(&mut data, 4)? != b"8BPS" || short(&mut data)? != 1 {
        return None;
    }
    take(&mut data, 6)?;
    let channels = short(&mut data)?;
    let h = long(&mut data)?;
    let w = long(&mut data)?;
    if !(3..=56).contains(&channels)
        || w == 0
        || h == 0
        || w > 16000
        || h > 16000
        || w * h > 40_000_000
        || short(&mut data)? != 8
        || short(&mut data)? != 3
    {
        return None;
    }
    for _ in 0..3 {
        let len = long(&mut data)?;
        take(&mut data, len)?;
    }
    let compression = short(&mut data)?;
    let mut lengths = match compression {
        0 => &[][..],
        1 => take(&mut data, 2 * h * channels)?,
        _ => return None,
    };
    let mut out = vec![0; w * h * 3];
    for channel in 0..3 {
        for y in 0..h {
            let mut row = Vec::with_capacity(w);
            if compression == 0 {
                row.extend_from_slice(take(&mut data, w)?)
            } else {
                let mut src = take(&mut data, short(&mut lengths)?)?;
                while !src.is_empty() && row.len() < w {
                    let code = take(&mut src, 1)?[0] as usize;
                    match code {
                        0..=127 => row.extend_from_slice(take(&mut src, code + 1)?),
                        128 => (),
                        _ => row.resize(row.len() + 257 - code, take(&mut src, 1)?[0]),
                    }
                }
                if row.len() != w {
                    return None;
                }
            }
            for (x, pixel) in row.into_iter().enumerate() {
                out[3 * (y * w + x) + channel] = pixel;
            }
        }
    }
    Some(DynamicImage::ImageRgb8(image::RgbImage::from_raw(
        w as u32, h as u32, out,
    )?))
}
#[test]
fn preview_formats_and_cache() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let file = root.join("a.svg");
    fs::write(&file,r#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><rect width="20" height="10" fill="red"/></svg>"#).unwrap();
    let first = decode(root, "a.svg", true).unwrap();
    assert_eq!(decode(root, "a.svg", true).unwrap(), first);
    fs::write(&file, "bad").unwrap();
    assert!(decode(root, "a.svg", true).is_err());
    let mut raw = b"8BPS".to_vec();
    raw.extend([
        0, 1, 0, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 1, 0, 0, 0, 1, 0, 8, 0, 3,
    ]);
    raw.extend([0; 12]);
    raw.extend([0, 0, 15, 16, 17]);
    assert_eq!(psd(&raw).unwrap().to_rgb8().as_raw(), &[15, 16, 17]);
    for n in 0..raw.len() {
        assert!(psd(&raw[..n]).is_none())
    }
    raw.truncate(38);
    raw.extend([0, 1, 0, 2, 0, 2, 0, 2, 0, 15, 0, 16, 0, 17]);
    assert_eq!(psd(&raw).unwrap().to_rgb8().as_raw(), &[15, 16, 17]);
    for ext in ["tga", "tiff", "exr", "hdr"] {
        let name = format!("sample.{ext}");
        let image = if matches!(ext, "exr" | "hdr") {
            DynamicImage::ImageRgb32F(image::Rgb32FImage::new(3, 3))
        } else {
            DynamicImage::new_rgb8(3, 3)
        };
        image.save(root.join(&name)).unwrap();
        assert!(decode(root, &name, true).is_ok(), "{name}");
    }
}
