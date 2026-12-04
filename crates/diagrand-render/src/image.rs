//! Pictures inside documents: finding them, and decoding them with care.
//!
//! A shape can show an image, which the document keeps as a file beside its
//! property list. Those files come from wherever the document came from, so
//! decoding one is reading untrusted data: the decoders used are written in
//! safe Rust, the size of what they may produce is capped before they start,
//! and a file that fails to decode costs the picture one image and nothing
//! else.

use std::collections::{BTreeMap, HashMap};
use std::io::Cursor;
use std::sync::Arc;

/// The most pixels an image inside a document may have. Decoded, an image is
/// four bytes a pixel, so this bounds one image at 256 MB.
pub const MAX_IMAGE_PIXELS: u64 = 64_000_000;

/// The longest side an image may have, which is the renderer's own limit.
const MAX_SIDE: u32 = u16::MAX as u32;

/// A decoded image: rows of pixels from the top, four bytes each, red, green,
/// blue and alpha, color not multiplied by alpha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    /// How many pixels make an inch of the image at its own size. At 72, a
    /// pixel is a point. It matters only to an image shown at its own size
    /// or tiled; one stretched to its shape is as large as its shape.
    pub dpi: u32,
}

/// Why an image could not be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageError {
    /// Not PNG, JPEG, TIFF or PDF, the kinds Diagrand reads.
    UnknownFormat,
    /// Larger than Diagrand will decode.
    TooLarge,
    /// A layout of pixels Diagrand does not read, such as CMYK.
    UnsupportedPixels,
    /// The file is damaged.
    Damaged,
}

impl std::fmt::Display for ImageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::UnknownFormat => "it is not a PNG, JPEG, TIFF or PDF file",
            Self::TooLarge => "it is larger than Diagrand draws",
            Self::UnsupportedPixels => {
                "its pixels are of a kind Diagrand does not read, such as CMYK"
            }
            Self::Damaged => "it is damaged",
        })
    }
}

impl Bitmap {
    /// An image of pixels that are a point each.
    pub fn new(width: u32, height: u32, rgba: Vec<u8>) -> Self {
        Self {
            width,
            height,
            rgba,
            dpi: 72,
        }
    }

    /// The size of the image in points, at its own size.
    pub fn natural_size(&self) -> kurbo::Size {
        let scale = 72.0 / f64::from(self.dpi.clamp(1, 100_000));
        kurbo::Size::new(
            f64::from(self.width) * scale,
            f64::from(self.height) * scale,
        )
    }

    /// Decodes an image file, telling its kind from its first bytes. A PDF
    /// is an image too: its first page, painted.
    pub fn decode(bytes: &[u8]) -> Result<Self, ImageError> {
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            decode_png(bytes)
        } else if bytes.starts_with(&[0xFF, 0xD8]) {
            decode_jpeg(bytes)
        } else if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") {
            decode_tiff(bytes)
        } else if is_pdf(bytes) {
            decode_pdf(bytes)
        } else {
            Err(ImageError::UnknownFormat)
        }
    }

    /// Builds a bitmap from pixels in one of the common layouts: 1, 2, 3 or
    /// 4 bytes a pixel for grey, grey with alpha, RGB and RGBA.
    fn from_samples(
        width: u32,
        height: u32,
        channels: usize,
        samples: &[u8],
    ) -> Result<Self, ImageError> {
        check_size(width, height)?;
        let pixels = width as usize * height as usize;
        if samples.len() < pixels * channels {
            return Err(ImageError::Damaged);
        }
        let mut rgba = Vec::with_capacity(pixels * 4);
        for pixel in samples[..pixels * channels].chunks_exact(channels) {
            match *pixel {
                [gray] => rgba.extend([gray, gray, gray, 255]),
                [gray, alpha] => rgba.extend([gray, gray, gray, alpha]),
                [r, g, b] => rgba.extend([r, g, b, 255]),
                [r, g, b, a] => rgba.extend([r, g, b, a]),
                _ => return Err(ImageError::UnsupportedPixels),
            }
        }
        Ok(Self::new(width, height, rgba))
    }

    /// The image as a PNG file.
    pub fn to_png(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        // Writing to memory cannot fail, and the sizes were checked on the
        // way in.
        if let Ok(mut writer) = encoder.write_header() {
            let _ = writer.write_image_data(&self.rgba);
        }
        out
    }
}

/// The largest color profile Diagrand will read. Real ones are a few
/// kilobytes, and a few hundred for the largest.
const MAX_PROFILE: usize = 4 << 20;

impl Bitmap {
    /// Converts the pixels to sRGB from the color space a profile embedded
    /// in the image file describes.
    ///
    /// A photograph from a phone is often in a wider space than sRGB, or in
    /// one made for bright screens; shown as if it were sRGB it looks grey
    /// and washed out. A profile that cannot be read, or that does not fit
    /// the pixels, leaves them as they are.
    fn convert_from_profile(&mut self, profile: &[u8]) {
        use moxcms::{ColorProfile, Layout, TransformOptions};

        if profile.is_empty() || profile.len() > MAX_PROFILE {
            return;
        }
        let Ok(source) = ColorProfile::new_from_slice(profile) else {
            return;
        };
        let Ok(transform) = source.create_transform_8bit(
            Layout::Rgba,
            &ColorProfile::new_srgb(),
            Layout::Rgba,
            TransformOptions::default(),
        ) else {
            return;
        };
        let mut converted = vec![0; self.rgba.len()];
        if transform.transform(&self.rgba, &mut converted).is_ok() {
            self.rgba = converted;
        }
    }
}

fn check_size(width: u32, height: u32) -> Result<(), ImageError> {
    let fits = (1..=MAX_SIDE).contains(&width)
        && (1..=MAX_SIDE).contains(&height)
        && u64::from(width) * u64::from(height) <= MAX_IMAGE_PIXELS;
    if fits {
        Ok(())
    } else {
        Err(ImageError::TooLarge)
    }
}

fn decode_png(bytes: &[u8]) -> Result<Bitmap, ImageError> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_limits(png::Limits {
        bytes: MAX_IMAGE_PIXELS as usize * 4,
    });
    // Palettes, 16-bit samples and the like all become 8-bit grey or RGB.
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|_| ImageError::Damaged)?;
    let (width, height, profile, dpi) = {
        let info = reader.info();
        // A picture of a screen with fine pixels says how fine they are,
        // and is half or a third the size its pixel count suggests.
        let dpi = info.pixel_dims.and_then(|dims| match dims.unit {
            png::Unit::Meter => Some((f64::from(dims.xppu) * 0.0254).round() as u32),
            png::Unit::Unspecified => None,
        });
        (
            info.width,
            info.height,
            info.icc_profile.as_ref().map(|profile| profile.to_vec()),
            dpi.filter(|dpi| (MIN_DPI..=MAX_DPI).contains(dpi)),
        )
    };
    check_size(width, height)?;
    let size = reader.output_buffer_size().ok_or(ImageError::TooLarge)?;
    let mut samples = vec![0; size];
    let frame = reader
        .next_frame(&mut samples)
        .map_err(|_| ImageError::Damaged)?;
    let channels = match frame.color_type {
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Indexed => return Err(ImageError::UnsupportedPixels),
    };
    let mut bitmap = Bitmap::from_samples(width, height, channels, &samples)?;
    if let Some(profile) = profile {
        bitmap.convert_from_profile(&profile);
    }
    if let Some(dpi) = dpi {
        bitmap.dpi = dpi;
    }
    Ok(bitmap)
}

/// The coarsest and finest pixels an image is believed about.
const MIN_DPI: u32 = 36;
const MAX_DPI: u32 = 2400;

/// The largest PDF that is painted as an image: 32 MiB.
const MAX_PDF_BYTES: usize = 32 << 20;

/// The most pixels a PDF is painted into. A page is painted at
/// [`PDF_DPI`] unless that would take more, and then more coarsely.
const MAX_PDF_PIXELS: f64 = 16_000_000.0;

/// How finely a PDF is painted: twice as fine as points, so that it stays
/// sharp when its shape is magnified a little.
const PDF_DPI: f64 = 144.0;

/// Whether a file is a PDF. The mark may come a little after the start.
/// What kind of picture a file is, by its first bytes, as the ending a file
/// of its kind has (`png`, `jpg`, `tiff`, `pdf`): `None` for one that is
/// none of those. That it says a kind does not mean it can be drawn.
pub fn picture_kind(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        Some("jpg")
    } else if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") {
        Some("tiff")
    } else if is_pdf(bytes) {
        Some("pdf")
    } else {
        None
    }
}

fn is_pdf(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(1024)];
    head.windows(5).any(|window| window == b"%PDF-")
}

/// Paints the first page of a PDF.
///
/// A PDF is a program for drawing a page, in a language with no loops and no
/// way to reach outside the page, and painting it runs nothing else: no
/// scripts, no actions, no links are followed. It is still by far the most
/// intricate kind of file a document can hold, so the painter is kept from
/// taking the program down with it: a file it cannot manage costs the
/// picture one image.
fn decode_pdf(bytes: &[u8]) -> Result<Bitmap, ImageError> {
    if bytes.len() > MAX_PDF_BYTES {
        return Err(ImageError::TooLarge);
    }
    let data = bytes.to_vec();
    std::panic::catch_unwind(move || paint_pdf(data)).unwrap_or(Err(ImageError::Damaged))
}

fn paint_pdf(data: Vec<u8>) -> Result<Bitmap, ImageError> {
    use hayro::hayro_interpret::InterpreterSettings;
    use hayro::hayro_syntax::Pdf;
    use hayro::{PixmapSettings, RenderCache, RenderSettings};

    let pdf = Pdf::new(data).map_err(|_| ImageError::Damaged)?;
    let page = pdf.pages().first().ok_or(ImageError::Damaged)?;
    let (width, height) = page.render_dimensions();
    let (width, height) = (f64::from(width), f64::from(height));
    if !(width.is_finite() && height.is_finite() && width >= 1.0 && height >= 1.0) {
        return Err(ImageError::Damaged);
    }
    let scale = (PDF_DPI / 72.0)
        .min((MAX_PDF_PIXELS / (width * height)).sqrt())
        .min(f64::from(MAX_SIDE) / width.max(height));
    if width * scale < 1.0 || height * scale < 1.0 {
        return Err(ImageError::TooLarge);
    }
    let pixmap = hayro::render(
        page,
        &RenderCache::new(),
        &InterpreterSettings::default(),
        &RenderSettings::default(),
        &PixmapSettings {
            x_scale: scale as f32,
            y_scale: scale as f32,
            ..PixmapSettings::default()
        },
    );
    let (pixels_wide, pixels_high) = (u32::from(pixmap.width()), u32::from(pixmap.height()));
    check_size(pixels_wide, pixels_high)?;
    // The painter multiplies color by alpha; a bitmap does not.
    let mut rgba = pixmap.data_as_u8_slice().to_vec();
    if rgba.len() != pixels_wide as usize * pixels_high as usize * 4 {
        return Err(ImageError::Damaged);
    }
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let alpha = u32::from(pixel[3]);
        if alpha != 0 && alpha != 255 {
            for channel in &mut pixel[..3] {
                *channel = ((u32::from(*channel) * 255 + alpha / 2) / alpha).min(255) as u8;
            }
        }
    }
    let mut bitmap = Bitmap::new(pixels_wide, pixels_high, rgba);
    bitmap.dpi = ((72.0 * scale).round() as u32).max(1);
    Ok(bitmap)
}

fn decode_jpeg(bytes: &[u8]) -> Result<Bitmap, ImageError> {
    let mut decoder = jpeg_decoder::Decoder::new(Cursor::new(bytes));
    decoder.read_info().map_err(|_| ImageError::Damaged)?;
    let info = decoder.info().ok_or(ImageError::Damaged)?;
    let (width, height) = (u32::from(info.width), u32::from(info.height));
    check_size(width, height)?;
    let samples = decoder.decode().map_err(|_| ImageError::Damaged)?;
    let channels = match info.pixel_format {
        jpeg_decoder::PixelFormat::L8 => 1,
        jpeg_decoder::PixelFormat::RGB24 => 3,
        _ => return Err(ImageError::UnsupportedPixels),
    };
    let mut bitmap = Bitmap::from_samples(width, height, channels, &samples)?;
    if let Some(profile) = decoder.icc_profile() {
        bitmap.convert_from_profile(&profile);
    }
    Ok(bitmap)
}

fn decode_tiff(bytes: &[u8]) -> Result<Bitmap, ImageError> {
    use tiff::ColorType;
    use tiff::decoder::{Decoder, DecodingResult, Limits};

    let mut limits = Limits::default();
    limits.decoding_buffer_size = MAX_IMAGE_PIXELS as usize * 8;
    limits.intermediate_buffer_size = MAX_IMAGE_PIXELS as usize * 8;
    let mut decoder = Decoder::new(Cursor::new(bytes))
        .map_err(|_| ImageError::Damaged)?
        .with_limits(limits);
    let (width, height) = decoder.dimensions().map_err(|_| ImageError::Damaged)?;
    check_size(width, height)?;
    let channels = match decoder.colortype().map_err(|_| ImageError::Damaged)? {
        ColorType::Gray(8 | 16) => 1,
        ColorType::GrayA(8 | 16) => 2,
        ColorType::RGB(8 | 16) => 3,
        ColorType::RGBA(8 | 16) => 4,
        _ => return Err(ImageError::UnsupportedPixels),
    };
    let profile = decoder.get_tag_u8_vec(tiff::tags::Tag::IccProfile).ok();
    let samples = match decoder.read_image().map_err(|_| ImageError::Damaged)? {
        DecodingResult::U8(samples) => samples,
        // The high byte of each 16-bit sample.
        DecodingResult::U16(samples) => samples.iter().map(|&sample| (sample >> 8) as u8).collect(),
        _ => return Err(ImageError::UnsupportedPixels),
    };
    let mut bitmap = Bitmap::from_samples(width, height, channels, &samples)?;
    if let Some(profile) = profile {
        bitmap.convert_from_profile(&profile);
    }
    Ok(bitmap)
}

/// Where the builder of a picture gets the images that shapes show.
pub trait Images {
    /// The image with a number, if the document has it and it can be read.
    fn image(&mut self, id: i64) -> Option<Arc<Bitmap>>;
}

/// A document with no images that can be drawn.
pub struct NoImages;

impl Images for NoImages {
    fn image(&mut self, _: i64) -> Option<Arc<Bitmap>> {
        None
    }
}

/// The images among the files a document carries beside its property list.
///
/// A shape names its image by number, and image 7 is the file called
/// `image7` with whatever extension. Each is decoded once, when first asked
/// for.
pub struct DocumentImages<'a> {
    files: &'a BTreeMap<String, Vec<u8>>,
    /// Images added to the document since it was read, which are not among
    /// its files until it is written.
    added: Option<&'a BTreeMap<String, Arc<Vec<u8>>>>,
    decoded: HashMap<i64, Option<Arc<Bitmap>>>,
}

impl<'a> DocumentImages<'a> {
    pub fn new(files: &'a BTreeMap<String, Vec<u8>>) -> Self {
        Self {
            files,
            added: None,
            decoded: HashMap::new(),
        }
    }

    /// The files of a document as read, and the images added to it since
    /// (`Document::added_images`), which come first.
    pub fn with_added(
        files: &'a BTreeMap<String, Vec<u8>>,
        added: &'a BTreeMap<String, Arc<Vec<u8>>>,
    ) -> Self {
        Self {
            added: Some(added),
            ..Self::new(files)
        }
    }

    fn find(&self, id: i64) -> Option<&'a [u8]> {
        let stem = format!("image{id}");
        let named = |name: &str| {
            // The name may be given with the folders it sits in.
            let file = name.rsplit('/').next().unwrap_or(name);
            file.split_once('.').map_or(file, |(stem, _)| stem) == stem
        };
        let added = self.added.and_then(|added| {
            added
                .iter()
                .find(|(name, _)| named(name))
                .map(|(_, bytes)| bytes.as_slice())
        });
        added.or_else(|| {
            self.files
                .iter()
                .find(|(name, _)| named(name))
                .map(|(_, bytes)| bytes.as_slice())
        })
    }
}

impl Images for DocumentImages<'_> {
    fn image(&mut self, id: i64) -> Option<Arc<Bitmap>> {
        if let Some(known) = self.decoded.get(&id) {
            return known.clone();
        }
        let decoded = self
            .find(id)
            .and_then(|bytes| Bitmap::decode(bytes).ok())
            .map(Arc::new);
        self.decoded.insert(id, decoded.clone());
        decoded
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checker() -> Bitmap {
        // Two by two: red, green, blue, and a half-clear white.
        Bitmap::new(
            2,
            2,
            vec![
                255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 128,
            ],
        )
    }

    #[test]
    fn a_png_survives_being_written_and_read() {
        let original = checker();
        let png = original.to_png();
        assert!(png.starts_with(b"\x89PNG"));
        assert_eq!(Bitmap::decode(&png), Ok(original));
    }

    #[test]
    fn what_is_not_an_image_is_refused_quietly() {
        assert_eq!(Bitmap::decode(b""), Err(ImageError::UnknownFormat));
        assert_eq!(
            Bitmap::decode(b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>"),
            Err(ImageError::UnknownFormat)
        );
        // A PDF is read as an image; this is not much of one.
        assert_eq!(Bitmap::decode(b"%PDF-1.4"), Err(ImageError::Damaged));
        // A file that starts like an image and is not one.
        assert_eq!(
            Bitmap::decode(b"\x89PNG\r\n\x1a\nnonsense"),
            Err(ImageError::Damaged)
        );
        assert_eq!(
            Bitmap::decode(&[0xFF, 0xD8, 0, 0, 0]),
            Err(ImageError::Damaged)
        );
        assert_eq!(
            Bitmap::decode(b"II*\0\xff\xff\xff\xff"),
            Err(ImageError::Damaged)
        );
        // Every cut of a real image is refused or read, and never panics.
        let png = checker().to_png();
        for length in 0..png.len() {
            let _ = Bitmap::decode(&png[..length]);
        }
    }

    #[test]
    fn an_image_too_large_is_not_decoded() {
        assert_eq!(check_size(70_000, 10), Err(ImageError::TooLarge));
        assert_eq!(check_size(60_000, 60_000), Err(ImageError::TooLarge));
        assert_eq!(check_size(0, 10), Err(ImageError::TooLarge));
        assert_eq!(check_size(8000, 8000), Ok(()));
    }

    #[test]
    fn grey_and_rgb_pixels_become_rgba() {
        let grey = Bitmap::from_samples(2, 1, 1, &[0, 200]).unwrap();
        assert_eq!(grey.rgba, [0, 0, 0, 255, 200, 200, 200, 255]);
        let rgb = Bitmap::from_samples(1, 1, 3, &[1, 2, 3]).unwrap();
        assert_eq!(rgb.rgba, [1, 2, 3, 255]);
        assert_eq!(
            Bitmap::from_samples(2, 2, 3, &[0; 5]),
            Err(ImageError::Damaged)
        );
    }

    #[test]
    fn a_document_s_images_are_found_by_number() {
        let mut files = BTreeMap::new();
        files.insert("image7.png".to_owned(), checker().to_png());
        files.insert("image70.png".to_owned(), b"not an image".to_vec());
        files.insert("preview.jpeg".to_owned(), Vec::new());
        let mut images = DocumentImages::new(&files);
        assert_eq!(images.image(7).as_deref(), Some(&checker()));
        assert_eq!(images.image(70), None);
        assert_eq!(images.image(8), None);
        // Asked again, the answer is remembered.
        assert_eq!(images.image(7).as_deref(), Some(&checker()));
    }

    /// A PNG of one pixel, saying it is in a color space.
    fn png_in(profile: Option<&[u8]>, pixel: [u8; 4]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut info = png::Info::with_size(1, 1);
        info.color_type = png::ColorType::Rgba;
        info.bit_depth = png::BitDepth::Eight;
        info.icc_profile = profile.map(|profile| profile.to_vec().into());
        let encoder = png::Encoder::with_info(&mut out, info).unwrap();
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&pixel).unwrap();
        writer.finish().unwrap();
        out
    }

    #[test]
    fn an_image_in_a_wider_color_space_is_brought_to_srgb() {
        // An orange, as a phone's camera would write it: in Display P3.
        let pixel = [200, 100, 50, 128];
        let p3 = moxcms::ColorProfile::new_display_p3().encode().unwrap();
        let plain = Bitmap::decode(&png_in(None, pixel)).unwrap();
        assert_eq!(plain.rgba, pixel);

        let converted = Bitmap::decode(&png_in(Some(&p3), pixel)).unwrap();
        let [r, g, b, a] = converted.rgba[..] else {
            panic!("not one pixel");
        };
        // The same color needs stronger numbers in the narrower space:
        // more red, less green. Shown unconverted it would look washed out.
        assert!(r > 205 && g < 98, "{:?}", converted.rgba);
        assert!(b < 60);
        // What is see-through stays as see-through as it was.
        assert_eq!(a, 128);

        // An image already in sRGB comes through as it was, give or take
        // rounding.
        let srgb = moxcms::ColorProfile::new_srgb().encode().unwrap();
        let same = Bitmap::decode(&png_in(Some(&srgb), pixel)).unwrap();
        for (now, before) in same.rgba.iter().zip(pixel) {
            assert!(now.abs_diff(before) <= 1, "{:?}", same.rgba);
        }
    }

    #[test]
    fn a_profile_that_cannot_be_read_changes_nothing() {
        let pixel = [200, 100, 50, 255];
        for profile in [&b"not a profile"[..], &[0; 200], &[]] {
            let bitmap = Bitmap::decode(&png_in(Some(profile), pixel)).unwrap();
            assert_eq!(bitmap.rgba, pixel);
        }
        // Every cut of a real profile is read or passed over, never a panic.
        let p3 = moxcms::ColorProfile::new_display_p3().encode().unwrap();
        for length in (0..p3.len()).step_by(7) {
            let mut bitmap = Bitmap::new(1, 1, pixel.to_vec());
            bitmap.convert_from_profile(&p3[..length]);
            assert_eq!(bitmap.rgba.len(), 4);
        }
    }
}
