//! imageops.rs - Various image manipulations (port of image.py,
//! histogram.py and the PIL enhancement algorithms Comix relied on).

use fast_image_resize as fr;
use image::{Rgba, RgbaImage};

/// A decoded page with the metadata Comix needs.
#[derive(Default)]
pub struct Decoded {
    /// The image (the first frame of an animation).
    pub img: RgbaImage,
    pub has_alpha: bool,
    /// Implied rotation from EXIF (0, 90, 180, 270).
    pub implied_rotation: u32,
    pub format_name: String,
    /// Frames of an animated GIF/WebP/PNG with their delay in ms (empty
    /// for still images).
    pub frames: Vec<(RgbaImage, u32)>,
}

impl Decoded {
    pub fn still(img: RgbaImage) -> Self {
        Decoded { img, ..Default::default() }
    }

    /// Total length of one loop of the animation, in ms.
    pub fn anim_len(&self) -> u64 {
        self.frames.iter().map(|f| f.1 as u64).sum()
    }

    /// Index of the frame shown <ms> after the animation started.
    pub fn frame_at(&self, ms: u64) -> usize {
        let len = self.anim_len();
        if self.frames.len() < 2 || len == 0 {
            return 0;
        }
        let mut t = ms % len;
        for (i, f) in self.frames.iter().enumerate() {
            if t < f.1 as u64 {
                return i;
            }
            t -= f.1 as u64;
        }
        0
    }

    /// Image of frame <i> (the still image when not animated).
    pub fn frame(&self, i: usize) -> &RgbaImage {
        self.frames.get(i).map(|f| &f.0).unwrap_or(&self.img)
    }
}

/// Animations use at most this much memory (bytes); longer ones show only
/// the frames that fit.
const MAX_ANIM_BYTES: u64 = 512 << 20;

fn anim_frames(bytes: &[u8], fmt: Option<image::ImageFormat>) -> Vec<(RgbaImage, u32)> {
    use image::AnimationDecoder;
    let cur = std::io::Cursor::new(bytes);
    let frames: Box<dyn Iterator<Item = image::ImageResult<image::Frame>>> = match fmt {
        Some(image::ImageFormat::Gif) => match image::codecs::gif::GifDecoder::new(cur) {
            Ok(d) => Box::new(d.into_frames()),
            Err(_) => return vec![],
        },
        Some(image::ImageFormat::WebP) => match image::codecs::webp::WebPDecoder::new(cur) {
            Ok(d) if d.has_animation() => Box::new(d.into_frames()),
            _ => return vec![],
        },
        Some(image::ImageFormat::Png) => match image::codecs::png::PngDecoder::new(cur) {
            Ok(d) if d.is_apng().unwrap_or(false) => match d.apng() {
                Ok(a) => Box::new(a.into_frames()),
                Err(_) => return vec![],
            },
            _ => return vec![],
        },
        _ => return vec![],
    };
    let mut out = Vec::new();
    let mut used = 0u64;
    for f in frames {
        let Ok(f) = f else { break };
        let (n, d) = f.delay().numer_denom_ms();
        // Browsers show delays under 20 ms as 100 ms; so does Comix.
        let ms = if d == 0 { 100 } else { n / d };
        let ms = if ms < 20 { 100 } else { ms };
        let buf = f.into_buffer();
        used += buf.len() as u64;
        if used > MAX_ANIM_BYTES {
            break;
        }
        out.push((buf, ms));
    }
    if out.len() < 2 { vec![] } else { out }
}

/// Colour management (embedded ICC profiles, CMYK) on or off.
static COLOR_MANAGEMENT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

pub fn set_color_management(on: bool) {
    COLOR_MANAGEMENT.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Register the JPEG XL decoder with the image crate (once).
pub fn init_codecs() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        jxl_oxide::integration::register_image_decoding_hook();
    });
}

/// True for the two signatures of JPEG XL (bare codestream and container).
pub fn is_jxl(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xFF, 0x0A]) || bytes.starts_with(&[0, 0, 0, 0x0C, b'J', b'X', b'L', b' ', 0x0D, 0x0A, 0x87, 0x0A])
}

/// Pages can be big (scans at 600 dpi, long webtoon strips): allow up to
/// 4 GiB per image instead of the image crate's 512 MiB.
fn limits() -> image::Limits {
    let mut l = image::Limits::default();
    l.max_alloc = Some(4 << 30);
    l
}

/// Convert <img> from the colours of its ICC profile to sRGB.
fn to_srgb(img: &mut RgbaImage, icc: &[u8]) {
    let Some(src) = qcms::Profile::new_from_slice(icc, false) else { return };
    if src.is_sRGB() {
        return;
    }
    let mut dst = qcms::Profile::new_sRGB();
    dst.precache_output_transform();
    if let Some(t) = qcms::Transform::new(&src, &dst, qcms::DataType::RGBA8, qcms::Intent::Perceptual) {
        t.apply(img);
    }
}

/// CMYK JPEG (print scans): the image crate converts it without its
/// profile, which gives dull or wrong colours. Decode it here instead.
fn decode_cmyk_jpeg(bytes: &[u8]) -> Option<RgbaImage> {
    let mut d = jpeg_decoder::Decoder::new(std::io::Cursor::new(bytes));
    d.read_info().ok()?;
    let info = d.info()?;
    if info.pixel_format != jpeg_decoder::PixelFormat::CMYK32 {
        return None;
    }
    let mut px = d.decode().ok()?;
    let (w, h) = (info.width as u32, info.height as u32);
    let icc = d.icc_profile();
    if let Some(src) = icc.as_deref().and_then(|p| qcms::Profile::new_from_slice(p, false)) {
        let mut dst = qcms::Profile::new_sRGB();
        dst.precache_output_transform();
        if let Some(t) = qcms::Transform::new_to(&src, &dst, qcms::DataType::CMYK, qcms::DataType::RGB8, qcms::Intent::Perceptual) {
            // qcms writes RGB over the start of the CMYK buffer.
            t.apply(&mut px);
            let mut out = RgbaImage::new(w, h);
            for (o, i) in out.pixels_mut().zip(px.chunks_exact(3)) {
                *o = Rgba([i[0], i[1], i[2], 255]);
            }
            return Some(out);
        }
    }
    // No usable profile: the simple conversion (jpeg-decoder gives the
    // amount of ink, having undone the inversion of Adobe files).
    let mut out = RgbaImage::new(w, h);
    for (o, i) in out.pixels_mut().zip(px.chunks_exact(4)) {
        let k = 255 - i[3] as u32;
        let f = |c: u8| ((255 - c as u32) * k / 255) as u8;
        *o = Rgba([f(i[0]), f(i[1]), f(i[2]), 255]);
    }
    Some(out)
}

pub fn decode(bytes: &[u8]) -> Option<Decoded> {
    init_codecs();
    let fmt = image::guess_format(bytes).ok();
    let cm = COLOR_MANAGEMENT.load(std::sync::atomic::Ordering::Relaxed);
    let (img, has_alpha) = match (fmt == Some(image::ImageFormat::Jpeg) && cm).then(|| decode_cmyk_jpeg(bytes)).flatten() {
        Some(img) => (img, false),
        None => {
            let mut r = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
            r.limits(limits());
            let mut dec = r.into_decoder().ok()?;
            let icc = if cm { image::ImageDecoder::icc_profile(&mut dec).ok().flatten() } else { None };
            let dynimg = image::DynamicImage::from_decoder(dec).ok()?;
            let has_alpha = dynimg.color().has_alpha();
            let mut img = dynimg.to_rgba8();
            if let Some(icc) = icc.filter(|p| p.len() > 128) {
                to_srgb(&mut img, &icc);
            }
            (img, has_alpha)
        }
    };
    let frames = anim_frames(bytes, fmt);
    let format_name = if is_jxl(bytes) { "JPEG XL".to_string() } else { fmt.map(format_name).unwrap_or_else(|| "?".into()) };
    Some(Decoded {
        img,
        has_alpha: has_alpha || !frames.is_empty(),
        implied_rotation: implied_rotation(bytes),
        format_name,
        frames,
    })
}

pub fn format_name(f: image::ImageFormat) -> String {
    use image::ImageFormat as F;
    match f {
        F::Jpeg => "JPEG",
        F::Png => "PNG",
        F::Gif => "GIF",
        F::Tiff => "TIFF",
        F::WebP => "WEBP",
        F::Bmp => "BMP",
        _ => "?",
    }
    .to_string()
}

/// Return (width, height) of an image without fully decoding it.
pub fn dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    init_codecs();
    image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?
        .into_dimensions()
        .ok()
}

/// The implied rotation of the image, as given by its EXIF orientation.
pub fn implied_rotation(bytes: &[u8]) -> u32 {
    let mut cur = std::io::Cursor::new(bytes);
    let Ok(ex) = exif::Reader::new().read_from_container(&mut cur) else { return 0 };
    let Some(f) = ex.get_field(exif::Tag::Orientation, exif::In::PRIMARY) else { return 0 };
    match f.value.get_uint(0) {
        Some(3) => 180,
        Some(6) => 90,
        Some(8) => 270,
        _ => 0,
    }
}

/// Size a <src_w>x<src_h> image gets when fitted into <width>x<height>
/// (negative = unbounded), *before* rotation is applied. Returns the
/// unrotated scaled size. Mirrors image.fit_in_rectangle().
pub fn fit_in_rectangle_size(src_w: u32, src_h: u32, width: i64, height: i64, scale_up: bool, rotation: u32) -> (u32, u32) {
    let (mut width, mut height) = (width, height);
    if width < 0 {
        width = 10000;
    } else if height < 0 {
        height = 10000;
    }
    width = width.max(1);
    height = height.max(1);
    if rotation == 90 || rotation == 270 {
        std::mem::swap(&mut width, &mut height);
    }
    let sw = src_w as i64;
    let sh = src_h as i64;
    if !scale_up && sw <= width && sh <= height {
        return (src_w, src_h);
    }
    if sw as f64 / width as f64 > sh as f64 / height as f64 {
        height = (sh * width / sw.max(1)).max(1);
    } else {
        width = (sw * height / sh.max(1)).max(1);
    }
    (width as u32, height as u32)
}

/// Allocated rectangles for two images side by side (<gap> px apart). Returns the
/// (width, height) boxes each image should then be fitted into.
/// Mirrors image.fit_2_in_rectangle().
pub fn fit_2_boxes(
    s1: (u32, u32),
    s2: (u32, u32),
    width: i64,
    height: i64,
    rotation1: u32,
    rotation2: u32,
    gap: i64,
) -> ((i64, i64), (i64, i64)) {
    let (mut width, mut height) = (width, height);
    if width < 0 {
        width = 10000;
    } else if height < 0 {
        height = 10000;
    }
    width -= gap;
    width = width.max(2);
    height = height.max(1);
    let (mut w1, mut h1) = (s1.0 as i64, s1.1 as i64);
    let (mut w2, mut h2) = (s2.0 as i64, s2.1 as i64);
    if rotation1 == 90 || rotation1 == 270 {
        std::mem::swap(&mut w1, &mut h1);
    }
    if rotation2 == 90 || rotation2 == 270 {
        std::mem::swap(&mut w2, &mut h2);
    }
    let total = (w1 + w2).max(1);
    let mut a1 = (w1 * width / total).max(1) as f64;
    let mut a2 = (w2 * width / total).max(1) as f64;
    let n1 = (w1 as f64 * (height as f64 / h1.max(1) as f64).min(a1 / w1.max(1) as f64)).round();
    let n2 = (w2 as f64 * (height as f64 / h2.max(1) as f64).min(a2 / w2.max(1) as f64)).round();
    if n1 < a1 {
        a2 += a1 - n1;
    } else {
        a1 += a2 - n2;
    }
    ((a1 as i64, height), (a2 as i64, height))
}

/// High quality resize (Lanczos3 for downscaling, CatmullRom for upscaling).
pub fn resize(src: &RgbaImage, w: u32, h: u32) -> RgbaImage {
    let w = w.max(1);
    let h = h.max(1);
    if src.width() == w && src.height() == h {
        return src.clone();
    }
    let src_img = match fr::images::ImageRef::new(src.width(), src.height(), src.as_raw(), fr::PixelType::U8x4) {
        Ok(i) => i,
        Err(_) => return image::imageops::resize(src, w, h, image::imageops::FilterType::Triangle),
    };
    let mut dst = fr::images::Image::new(w, h, fr::PixelType::U8x4);
    let filter = if w < src.width() { fr::FilterType::Lanczos3 } else { fr::FilterType::CatmullRom };
    let opts = fr::ResizeOptions::new().resize_alg(fr::ResizeAlg::Convolution(filter));
    let mut resizer = fr::Resizer::new();
    if resizer.resize(&src_img, &mut dst, &opts).is_err() {
        return image::imageops::resize(src, w, h, image::imageops::FilterType::Triangle);
    }
    RgbaImage::from_raw(w, h, dst.into_vec()).unwrap_or_else(|| RgbaImage::new(w, h))
}

/// Composite an image with alpha onto a checkerboard (8 px, 0x777777 /
/// 0x999999) or plain white background.
pub fn composite_background(img: &mut RgbaImage, checkered: bool) {
    for (x, y, p) in img.enumerate_pixels_mut() {
        let a = p[3] as u32;
        if a == 255 {
            continue;
        }
        let bg: u32 = if checkered {
            if ((x / 8) + (y / 8)) % 2 == 0 { 0x77 } else { 0x99 }
        } else {
            0xFF
        };
        for c in 0..3 {
            p[c] = ((p[c] as u32 * a + bg * (255 - a) + 127) / 255) as u8;
        }
        p[3] = 255;
    }
}

pub fn rotate(img: RgbaImage, rotation: u32) -> RgbaImage {
    match rotation {
        90 => image::imageops::rotate90(&img),
        180 => image::imageops::rotate180(&img),
        270 => image::imageops::rotate270(&img),
        _ => img,
    }
}

/// Full display pipeline of fit_in_rectangle(): scale to the (unrotated)
/// size, give transparent images a background, then rotate.
pub fn scale_for_display(img: &RgbaImage, has_alpha: bool, w: u32, h: u32, rotation: u32, checkered: bool) -> RgbaImage {
    let mut out = resize(img, w, h);
    if has_alpha {
        composite_background(&mut out, checkered);
    }
    rotate(out, rotation)
}

pub fn flip(img: RgbaImage, horizontal: bool) -> RgbaImage {
    if horizontal {
        image::imageops::flip_horizontal(&img)
    } else {
        image::imageops::flip_vertical(&img)
    }
}

/// Return an image with <thickness> px border of <colour> (RGBA) added.
pub fn add_border(img: &RgbaImage, thickness: u32, colour: [u8; 4]) -> RgbaImage {
    let mut c = RgbaImage::from_pixel(img.width() + thickness * 2, img.height() + thickness * 2, Rgba(colour));
    image::imageops::replace(&mut c, img, thickness as i64, thickness as i64);
    c
}

/// Most commonly occurring pixel value along the four edges.
pub fn most_common_edge_colour(img: &RgbaImage) -> [u8; 3] {
    use std::collections::HashMap;
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return [0, 0, 0];
    }
    let mut counts: HashMap<[u8; 3], u32> = HashMap::new();
    let mut add = |x: u32, y: u32| {
        let p = img.get_pixel(x, y);
        *counts.entry([p[0], p[1], p[2]]).or_insert(0) += 1;
    };
    for x in 0..w {
        add(x, 0);
        add(x, h - 1);
    }
    for y in 0..h {
        add(0, y);
        add(w - 1, y);
    }
    counts.into_iter().max_by_key(|(_, c)| *c).map(|(k, _)| k).unwrap_or([0, 0, 0])
}

/// The ImageEnhancer values; 1.0 means no change.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Enhance {
    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub sharpness: f32,
    pub autocontrast: bool,
    /// Negative image (MComix "invert colour").
    pub invert: bool,
}

impl Default for Enhance {
    fn default() -> Self {
        Enhance { brightness: 1.0, contrast: 1.0, saturation: 1.0, sharpness: 1.0, autocontrast: false, invert: false }
    }
}

impl Enhance {
    pub fn is_identity(&self) -> bool {
        *self == Enhance::default()
    }
}

#[inline]
fn clamp8(v: f32) -> u8 {
    v.round().clamp(0.0, 255.0) as u8
}

/// Same algorithms as PIL's ImageEnhance (blend with a degenerate image)
/// and ImageOps.autocontrast(cutoff=0.1).
pub fn enhance(img: &mut RgbaImage, e: &Enhance, has_alpha: bool) {
    if e.brightness != 1.0 {
        let f = e.brightness;
        for p in img.pixels_mut() {
            for c in 0..3 {
                p[c] = clamp8(p[c] as f32 * f);
            }
        }
    }
    if e.autocontrast && !has_alpha {
        autocontrast(img, 0.1);
    } else if e.contrast != 1.0 {
        // Degenerate: mean of the greyscale image, rounded.
        let mut sum: u64 = 0;
        for p in img.pixels() {
            sum += luma(p) as u64;
        }
        let n = (img.width() as u64 * img.height() as u64).max(1);
        let mean = (sum as f32 / n as f32 + 0.5).floor();
        let f = e.contrast;
        for p in img.pixels_mut() {
            for c in 0..3 {
                p[c] = clamp8(mean + (p[c] as f32 - mean) * f);
            }
        }
    }
    if e.saturation != 1.0 {
        let f = e.saturation;
        for p in img.pixels_mut() {
            let l = luma(p) as f32;
            for c in 0..3 {
                p[c] = clamp8(l + (p[c] as f32 - l) * f);
            }
        }
    }
    if e.sharpness != 1.0 {
        let smooth = smooth_filter(img);
        let f = e.sharpness;
        for (p, s) in img.pixels_mut().zip(smooth.pixels()) {
            for c in 0..3 {
                p[c] = clamp8(s[c] as f32 + (p[c] as f32 - s[c] as f32) * f);
            }
        }
    }
    if e.invert {
        for p in img.pixels_mut() {
            for c in 0..3 {
                p[c] = 255 - p[c];
            }
        }
    }
}

#[inline]
fn luma(p: &Rgba<u8>) -> u8 {
    // PIL "L" conversion (ITU-R 601-2).
    ((p[0] as u32 * 299 + p[1] as u32 * 587 + p[2] as u32 * 114) / 1000) as u8
}

/// PIL ImageFilter.SMOOTH: 3x3 kernel (1 1 1 / 1 5 1 / 1 1 1) / 13,
/// border pixels kept as they are.
fn smooth_filter(img: &RgbaImage) -> RgbaImage {
    let (w, h) = img.dimensions();
    let mut out = img.clone();
    if w < 3 || h < 3 {
        return out;
    }
    let raw = img.as_raw();
    let idx = |x: u32, y: u32| ((y * w + x) * 4) as usize;
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            for c in 0..3 {
                let mut acc: u32 = 0;
                for dy in 0..3u32 {
                    for dx in 0..3u32 {
                        let v = raw[idx(x + dx - 1, y + dy - 1) + c] as u32;
                        acc += if dx == 1 && dy == 1 { v * 5 } else { v };
                    }
                }
                out.get_pixel_mut(x, y)[c] = ((acc as f32 / 13.0).round()).min(255.0) as u8;
            }
        }
    }
    out
}

fn autocontrast(img: &mut RgbaImage, cutoff: f32) {
    let mut luts = [[0u8; 256]; 3];
    let n = img.width() as u64 * img.height() as u64;
    for c in 0..3 {
        let mut hist = [0u64; 256];
        for p in img.pixels() {
            hist[p[c] as usize] += 1;
        }
        let cut = (n as f32 * cutoff / 100.0) as u64;
        // Cut off pixels from both ends of the histogram.
        let mut h = hist;
        let mut rem = cut;
        for v in h.iter_mut() {
            if rem == 0 {
                break;
            }
            let t = (*v).min(rem);
            *v -= t;
            rem -= t;
        }
        let mut rem = cut;
        for v in h.iter_mut().rev() {
            if rem == 0 {
                break;
            }
            let t = (*v).min(rem);
            *v -= t;
            rem -= t;
        }
        let lo = h.iter().position(|&v| v > 0).unwrap_or(0);
        let hi = h.iter().rposition(|&v| v > 0).unwrap_or(255);
        for (i, l) in luts[c].iter_mut().enumerate() {
            if hi <= lo {
                *l = i as u8;
            } else {
                let scale = 255.0 / (hi - lo) as f32;
                let offset = -(lo as f32) * scale;
                *l = clamp8(i as f32 * scale + offset);
            }
        }
    }
    for p in img.pixels_mut() {
        for c in 0..3 {
            p[c] = luts[c][p[c] as usize];
        }
    }
}

/// Draw an RGB histogram like histogram.draw_histogram(): 262x<height>.
pub fn draw_histogram(img: &RgbaImage, height: u32, fill: u8, text: bool) -> RgbaImage {
    let ih = height - 4;
    let mut im = RgbaImage::from_pixel(258, ih, Rgba([30, 30, 30, 255]));
    let mut hist = [[0u64; 256]; 3];
    for p in img.pixels() {
        for c in 0..3 {
            hist[c][p[c] as usize] += 1;
        }
    }
    let maximum = hist.iter().flat_map(|h| h.iter()).copied().max().unwrap_or(1).max(1);
    let y_scale = (height as f64 - 6.0) / maximum as f64;
    let r: Vec<i64> = (0..256).map(|n| (hist[0][n] as f64 * y_scale) as i64).collect();
    let g: Vec<i64> = (0..256).map(|n| (hist[1][n] as f64 * y_scale) as i64).collect();
    let b: Vec<i64> = (0..256).map(|n| (hist[2][n] as f64 * y_scale) as i64).collect();
    let hh = height as i64;
    let put = |im: &mut RgbaImage, x: i64, y: i64, f: &dyn Fn(&mut Rgba<u8>)| {
        if x >= 0 && y >= 0 && (x as u32) < im.width() && (y as u32) < im.height() {
            f(im.get_pixel_mut(x as u32, y as u32));
        }
    };
    for x in 0..256usize {
        let top = r[x].max(g[x]).max(b[x]);
        for y in 1..=top {
            let px = Rgba([
                if y <= r[x] { fill } else { 0 },
                if y <= g[x] { fill } else { 0 },
                if y <= b[x] { fill } else { 0 },
                255,
            ]);
            put(&mut im, x as i64 + 1, hh - 5 - y, &|p| *p = px);
        }
    }
    let chans: [(&Vec<i64>, usize); 3] = [(&r, 0), (&g, 1), (&b, 2)];
    for x in 1..256usize {
        for (v, c) in chans {
            let mut ys: Vec<i64> = ((v[x - 1] + 1)..=v[x]).collect();
            if v[x] != 0 {
                ys.push(v[x]);
            }
            for y in ys {
                put(&mut im, x as i64 + 1, hh - 5 - y, &|p| p[c] = 255);
            }
            for y in (v[x] + 1)..=v[x - 1] {
                put(&mut im, x as i64, hh - 5 - y, &|p| p[c] = 255);
            }
        }
    }
    if text {
        let s = format!("max: {}", maximum);
        draw_small_text(&mut im, 2, 1, &s, [255, 255, 255]);
    }
    let im = add_border(&im, 1, [80, 80, 80, 255]);
    add_border(&im, 1, [0, 0, 0, 255])
}

/// Tiny 5x7 bitmap font for page numbers on thumbnails (the original used
/// PIL's built-in font the same way).
const GLYPHS: &[(char, [u8; 7])] = &[
    ('0', [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E]),
    ('1', [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E]),
    ('2', [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F]),
    ('3', [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E]),
    ('4', [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02]),
    ('5', [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E]),
    ('6', [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E]),
    ('7', [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08]),
    ('8', [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E]),
    ('9', [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C]),
    ('m', [0x00, 0x00, 0x1A, 0x15, 0x15, 0x11, 0x11]),
    ('a', [0x00, 0x00, 0x0E, 0x01, 0x0F, 0x11, 0x0F]),
    ('x', [0x00, 0x00, 0x11, 0x0A, 0x04, 0x0A, 0x11]),
    (':', [0x00, 0x0C, 0x0C, 0x00, 0x0C, 0x0C, 0x00]),
];

pub fn draw_small_text(img: &mut RgbaImage, x0: u32, y0: u32, s: &str, col: [u8; 3]) {
    for (i, ch) in s.chars().enumerate() {
        let Some((_, rows)) = GLYPHS.iter().find(|(c, _)| *c == ch) else { continue };
        for (ry, row) in rows.iter().enumerate() {
            for rx in 0..5u32 {
                if row & (0x10 >> rx) != 0 {
                    let x = x0 + i as u32 * 6 + rx;
                    let y = y0 + ry as u32;
                    if x < img.width() && y < img.height() {
                        img.put_pixel(x, y, Rgba([col[0], col[1], col[2], 255]));
                    }
                }
            }
        }
    }
}

/// Add page number <page> in a black rectangle in the top left corner.
pub fn add_page_number(img: &mut RgbaImage, page: usize) {
    let text = page.to_string();
    let w = (6 * text.len() as u32 + 2).min(img.width());
    let h = 10u32.min(img.height());
    for y in 0..h {
        for x in 0..w {
            img.put_pixel(x, y, Rgba([0, 0, 0, 255]));
        }
    }
    draw_small_text(img, 1, 1, &text, [255, 255, 255]);
}

/// Thumbnail that fits in <w>x<h> (never upscaled), alpha flattened on the
/// checkerboard like the original sidebar did.
pub fn make_thumbnail(d: &Decoded, w: u32, h: u32, rotation: u32) -> RgbaImage {
    let (tw, th) = fit_in_rectangle_size(d.img.width(), d.img.height(), w as i64, h as i64, false, rotation);
    scale_for_display(&d.img, d.has_alpha, tw, th, rotation, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fit_same_as_python() {
        // 1536x2048 in 500x700 best fit -> width bound: 1536/500=3.07 > 2048/700=2.93
        assert_eq!(fit_in_rectangle_size(1536, 2048, 500, 700, false, 0), (500, 666));
        // small image without stretch keeps its size
        assert_eq!(fit_in_rectangle_size(100, 100, 500, 700, false, 0), (100, 100));
        // fit width with unbounded height
        assert_eq!(fit_in_rectangle_size(1000, 3000, 500, -1, false, 0), (500, 1500));
        // rotation swaps the box
        assert_eq!(fit_in_rectangle_size(2000, 1000, 500, 1000, false, 90), (1000, 500));
    }
    #[test]
    fn two_boxes() {
        let (a, b) = fit_2_boxes((1000, 1500), (1000, 1500), 1002, 750, 0, 0, 2);
        assert_eq!(a.1, 750);
        assert_eq!(b.1, 750);
        assert!(a.0 + b.0 <= 1000);
    }
    #[test]
    fn enhance_identity() {
        let mut img = RgbaImage::from_pixel(4, 4, Rgba([100, 150, 200, 255]));
        let orig = img.clone();
        enhance(&mut img, &Enhance::default(), false);
        assert_eq!(img, orig);
        enhance(&mut img, &Enhance { brightness: 2.0, ..Default::default() }, false);
        assert_eq!(img.get_pixel(0, 0)[0], 200);
    }
}
