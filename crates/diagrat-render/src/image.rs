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
/// blue and alpha, colour not multiplied by alpha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Why an image could not be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageError {
    /// Not PNG, JPEG or TIFF, the kinds diagrat reads.
    UnknownFormat,
    /// Larger than diagrat will decode.
    TooLarge,
    /// A layout of pixels diagrat does not read, such as CMYK.
    UnsupportedPixels,
    /// The file is damaged.
    Damaged,
}

impl Bitmap {
    /// Decodes an image file, telling its kind from its first bytes.
    pub fn decode(bytes: &[u8]) -> Result<Self, ImageError> {
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            decode_png(bytes)
        } else if bytes.starts_with(&[0xFF, 0xD8]) {
            decode_jpeg(bytes)
        } else if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") {
            decode_tiff(bytes)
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
        Ok(Self {
            width,
            height,
            rgba,
        })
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
    let (width, height) = {
        let info = reader.info();
        (info.width, info.height)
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
    Bitmap::from_samples(width, height, channels, &samples)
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
    Bitmap::from_samples(width, height, channels, &samples)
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
    let samples = match decoder.read_image().map_err(|_| ImageError::Damaged)? {
        DecodingResult::U8(samples) => samples,
        // The high byte of each 16-bit sample.
        DecodingResult::U16(samples) => samples.iter().map(|&sample| (sample >> 8) as u8).collect(),
        _ => return Err(ImageError::UnsupportedPixels),
    };
    Bitmap::from_samples(width, height, channels, &samples)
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
    decoded: HashMap<i64, Option<Arc<Bitmap>>>,
}

impl<'a> DocumentImages<'a> {
    pub fn new(files: &'a BTreeMap<String, Vec<u8>>) -> Self {
        Self {
            files,
            decoded: HashMap::new(),
        }
    }

    fn find(&self, id: i64) -> Option<&'a [u8]> {
        let stem = format!("image{id}");
        self.files
            .iter()
            .find(|(name, _)| {
                // The name may be given with the folders it sits in.
                let file = name.rsplit('/').next().unwrap_or(name);
                file.split_once('.').map_or(file, |(stem, _)| stem) == stem
            })
            .map(|(_, bytes)| bytes.as_slice())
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
        Bitmap {
            width: 2,
            height: 2,
            rgba: vec![
                255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 128,
            ],
        }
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
        assert_eq!(Bitmap::decode(b"%PDF-1.4"), Err(ImageError::UnknownFormat));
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
}
