//! Colours, brought to sRGB.
//!
//! A document states each colour in a space of its own: sRGB, a grey with a
//! gamma, Adobe RGB, or an ICC profile the document carries, most often
//! Display P3. Everything a picture is made of is in sRGB, so each colour is
//! converted once, as the display list is built. Shown unconverted, a Display
//! P3 colour looks duller than it should.

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use diagrand_model::{Color, Components, Document};
use moxcms::{ColorProfile, DataColorSpace, Layout, TransformF64Executor, TransformOptions};

use crate::display::Rgba;

/// The most colour profiles taken from one document.
const MAX_PROFILES: usize = 64;

/// The largest colour profile that is read: 4 MiB. The ones documents carry
/// are a few hundred bytes to a few kilobytes.
const MAX_PROFILE: usize = 4 << 20;

/// The colour spaces of a document: what is needed to bring its colours to
/// sRGB. The default knows the spaces that have names; [`Colors::of`] adds the
/// profiles a document carries.
#[derive(Clone, PartialEq, Default)]
pub struct Colors {
    /// Each profile under the name colours use for it.
    profiles: Arc<Vec<(String, Vec<u8>)>>,
}

impl fmt::Debug for Colors {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list()
            .entries(self.profiles.iter().map(|(name, _)| name))
            .finish()
    }
}

impl Colors {
    /// The colour spaces of a document.
    pub fn of(document: &Document) -> Self {
        let mut colors = Self::default();
        for (name, profile) in document.color_profiles() {
            colors = colors.with_profile(name, profile);
        }
        colors
    }

    /// Adds an ICC profile under the name colours will use for it. A profile
    /// that is too large, or one too many, is left out, and colours that name
    /// it are drawn as they stand.
    pub fn with_profile(mut self, name: &str, profile: &[u8]) -> Self {
        let known = self.profiles.iter().any(|(known, _)| known == name);
        if !known
            && self.profiles.len() < MAX_PROFILES
            && !profile.is_empty()
            && profile.len() <= MAX_PROFILE
        {
            Arc::make_mut(&mut self.profiles).push((name.to_owned(), profile.to_vec()));
        }
        self
    }

    /// A colour in sRGB, as 8-bit red, green, blue and alpha. Colours outside
    /// what sRGB can show are clipped.
    ///
    /// Converting many colours is quicker through a [`Converter`], which
    /// reads each profile once.
    pub fn to_srgb(&self, color: &Color) -> Rgba {
        Converter::new(self).rgba(color)
    }
}

/// Which of a profile's uses a transform is for: a profile for one kind of
/// component cannot convert another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Kind {
    Rgb,
    Gray,
    Cmyk,
}

/// Converts the colours of one picture, reading each profile once.
pub(crate) struct Converter<'a> {
    colors: &'a Colors,
    transforms: HashMap<(&'a str, Kind), Option<Arc<TransformF64Executor>>>,
}

impl<'a> Converter<'a> {
    pub(crate) fn new(colors: &'a Colors) -> Self {
        Self {
            colors,
            transforms: HashMap::new(),
        }
    }

    /// The colour in sRGB.
    pub(crate) fn rgba(&mut self, color: &Color) -> Rgba {
        let [r, g, b] = self.rgb(color);
        [r, g, b, color.alpha].map(|value| {
            let bounded = if value.is_nan() {
                0.0
            } else {
                value.clamp(0.0, 1.0)
            };
            (bounded * 255.0).round() as u8
        })
    }

    fn rgb(&mut self, color: &Color) -> [f64; 3] {
        let space = color.space.as_deref();
        if let Some(converted) = space.and_then(|space| self.through_profile(space, color)) {
            return converted;
        }
        match color.components {
            Components::Rgb { r, g, b } => match space {
                // A colour that names no space is from before documents named
                // them, when colours were in Cocoa's calibrated space: Generic
                // RGB, the same space `grgb` names.
                None | Some("grgb") => matrix(
                    [r, g, b].map(|c| power(c, 1.8)),
                    [
                        [1.0253, -0.0266, 0.0013],
                        [0.0194, 0.9480, 0.0326],
                        [-0.0018, -0.0014, 1.0032],
                    ],
                )
                .map(encode),
                // Adobe RGB (1998).
                Some("argb") => matrix(
                    [r, g, b].map(|c| power(c, 2.199_218_75)),
                    [
                        [1.398_36, -0.398_36, 0.0],
                        [0.0, 1.0, 0.0],
                        [0.0, -0.042_93, 1.042_93],
                    ],
                )
                .map(encode),
                // sRGB, the device's own space (`drgb`), and any name Diagrand
                // does not know: the numbers as they stand.
                Some(_) => [r, g, b],
            },
            Components::Gray { w } => match space {
                // Generic grey with a gamma of 2.2.
                Some("gg22") => [encode(power(w, 2.2)); 3],
                // The calibrated white of old documents has a gamma of 1.8.
                None => [encode(power(w, 1.8)); 3],
                Some(_) => [w; 3],
            },
            // With no profile to say what the inks are, the plain rule.
            Components::Cmyk { c, m, y, k } => [
                (1.0 - c) * (1.0 - k),
                (1.0 - m) * (1.0 - k),
                (1.0 - y) * (1.0 - k),
            ],
        }
    }

    /// Converts a colour through the profile its space names, if the
    /// document carries such a profile and it suits the colour.
    fn through_profile(&mut self, space: &str, color: &Color) -> Option<[f64; 3]> {
        let colors = self.colors;
        let (name, profile) = colors.profiles.iter().find(|(name, _)| name == space)?;
        let (kind, source): (Kind, Vec<f64>) = match color.components {
            Components::Rgb { r, g, b } => (Kind::Rgb, vec![r, g, b]),
            Components::Gray { w } => (Kind::Gray, vec![w]),
            Components::Cmyk { c, m, y, k } => (Kind::Cmyk, vec![c, m, y, k]),
        };
        let transform = self
            .transforms
            .entry((name.as_str(), kind))
            .or_insert_with(|| transform(profile, kind))
            .as_ref()?;
        // Profiles are defined from 0 to 1.
        let source: Vec<f64> = source
            .into_iter()
            .map(|value| {
                if value.is_nan() {
                    0.0
                } else {
                    value.clamp(0.0, 1.0)
                }
            })
            .collect();
        let mut converted = [0.0; 3];
        transform.transform(&source, &mut converted).ok()?;
        converted
            .iter()
            .all(|value| value.is_finite())
            .then_some(converted)
    }
}

/// The transform from a profile to sRGB for one kind of component. `None`
/// when the profile cannot be read or is for another kind.
fn transform(profile: &[u8], kind: Kind) -> Option<Arc<TransformF64Executor>> {
    let source = ColorProfile::new_from_slice(profile).ok()?;
    let layout = match (kind, source.color_space) {
        (Kind::Rgb, DataColorSpace::Rgb) => Layout::Rgb,
        (Kind::Gray, DataColorSpace::Gray) => Layout::Gray,
        // Four inks travel in the four places of red, green, blue and alpha.
        (Kind::Cmyk, DataColorSpace::Cmyk) => Layout::Rgba,
        _ => return None,
    };
    source
        .create_transform_f64(
            layout,
            &ColorProfile::new_srgb(),
            Layout::Rgb,
            TransformOptions::default(),
        )
        .ok()
}

/// `value` to a power, keeping the sign of values below nothing.
fn power(value: f64, exponent: f64) -> f64 {
    value.abs().powf(exponent).copysign(value)
}

/// Linear light to sRGB's encoding.
fn encode(linear: f64) -> f64 {
    let magnitude = linear.abs();
    let encoded = if magnitude <= 0.003_130_8 {
        12.92 * magnitude
    } else {
        1.055 * magnitude.powf(1.0 / 2.4) - 0.055
    };
    encoded.copysign(linear)
}

fn matrix(rgb: [f64; 3], rows: [[f64; 3]; 3]) -> [f64; 3] {
    rows.map(|row| row[0] * rgb[0] + row[1] * rgb[1] + row[2] * rgb[2])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn in_space(r: f64, g: f64, b: f64, space: Option<&str>) -> Color {
        let mut color = Color::srgb(r, g, b);
        color.space = space.map(str::to_owned);
        color
    }

    fn gray(w: f64, space: Option<&str>) -> Color {
        let mut color = Color::srgb(0.0, 0.0, 0.0);
        color.components = Components::Gray { w };
        color.space = space.map(str::to_owned);
        color
    }

    #[test]
    fn srgb_and_unknown_names_are_taken_as_they_stand() {
        let colors = Colors::default();
        for space in ["srgb", "drgb", "something new"] {
            let color = in_space(0.2, 0.4, 0.6, Some(space));
            assert_eq!(colors.to_srgb(&color), [51, 102, 153, 255], "{space}");
        }
        let mut faint = Color::srgb(1.0, 0.0, 0.0);
        faint.alpha = 0.5;
        assert_eq!(colors.to_srgb(&faint), [255, 0, 0, 128]);
        // Values out of range, and values that are not numbers, do no harm.
        let wild = in_space(7.0, -3.0, f64::NAN, Some("srgb"));
        assert_eq!(colors.to_srgb(&wild), [255, 0, 0, 255]);
    }

    #[test]
    fn black_and_white_are_black_and_white_in_every_space() {
        let p3 = ColorProfile::new_display_p3().encode().unwrap();
        let colors = Colors::default().with_profile("p3", &p3);
        for space in [None, Some("srgb"), Some("grgb"), Some("argb"), Some("p3")] {
            assert_eq!(
                colors.to_srgb(&in_space(0.0, 0.0, 0.0, space)),
                [0, 0, 0, 255],
                "{space:?}"
            );
            assert_eq!(
                colors.to_srgb(&in_space(1.0, 1.0, 1.0, space)),
                [255, 255, 255, 255],
                "{space:?}"
            );
        }
        for space in [None, Some("gg22"), Some("other")] {
            assert_eq!(colors.to_srgb(&gray(0.0, space)), [0, 0, 0, 255]);
            assert_eq!(colors.to_srgb(&gray(1.0, space)), [255, 255, 255, 255]);
        }
    }

    #[test]
    fn a_colour_in_a_profile_the_document_carries_is_converted() {
        let p3 = ColorProfile::new_display_p3().encode().unwrap();
        let colors = Colors::default().with_profile("0123abcd", &p3);
        // A green from a document OmniGraffle wrote in Display P3. In the
        // narrower space the same green needs less red and less blue.
        let green = in_space(0.55, 0.862, 0.483, Some("0123abcd"));
        let [r, g, b, a] = colors.to_srgb(&green);
        assert!(r < 125 && g >= 220 && b < 118, "{:?}", [r, g, b]);
        assert_eq!(a, 255);
        // Without the profile the numbers are used as they stand.
        assert_eq!(Colors::default().to_srgb(&green), [140, 220, 123, 255]);
        // A grey is the same grey in both spaces.
        let grey = colors.to_srgb(&in_space(0.5, 0.5, 0.5, Some("0123abcd")));
        assert!(grey[..3].iter().all(|value| value.abs_diff(128) <= 1));
    }

    #[test]
    fn greys_follow_the_gamma_of_their_space() {
        let colors = Colors::default();
        // A gamma of 2.2 is close to sRGB's own curve.
        let near = colors.to_srgb(&gray(0.5, Some("gg22")));
        assert!(near[0].abs_diff(128) <= 2 && near[0] == near[1] && near[1] == near[2]);
        // The calibrated spaces of old documents have a gamma of 1.8, and
        // their middle greys are lighter in sRGB.
        let old = colors.to_srgb(&gray(0.5, None));
        assert!((144..=150).contains(&old[0]), "{old:?}");
        let old_rgb = colors.to_srgb(&in_space(0.5, 0.5, 0.5, None));
        assert!(old_rgb[..3].iter().all(|value| value.abs_diff(old[0]) <= 2));
        // Adobe RGB's green is beyond sRGB's: it clips.
        let green = colors.to_srgb(&in_space(0.0, 1.0, 0.0, Some("argb")));
        assert_eq!(green, [0, 255, 0, 255]);
        let red = colors.to_srgb(&in_space(0.8, 0.2, 0.2, Some("argb")));
        assert!(red[0] > 210, "{red:?}");
    }

    #[test]
    fn inks_without_a_profile_use_the_plain_rule() {
        let mut color = Color::srgb(0.0, 0.0, 0.0);
        color.components = Components::Cmyk {
            c: 1.0,
            m: 0.0,
            y: 0.0,
            k: 0.5,
        };
        color.space = Some("dcmyk".into());
        assert_eq!(Colors::default().to_srgb(&color), [0, 128, 128, 255]);
    }

    #[test]
    fn a_profile_that_cannot_be_read_changes_nothing() {
        let color = in_space(0.2, 0.4, 0.6, Some("bad"));
        for profile in [&b"not a profile"[..], &[0; 300]] {
            let colors = Colors::default().with_profile("bad", profile);
            assert_eq!(colors.to_srgb(&color), [51, 102, 153, 255]);
        }
        // An empty profile is not kept at all, nor is a second under one name.
        let p3 = ColorProfile::new_display_p3().encode().unwrap();
        let colors = Colors::default()
            .with_profile("bad", &[])
            .with_profile("bad", &p3)
            .with_profile("bad", b"later");
        assert_eq!(colors.profiles.len(), 1);
        assert_ne!(colors.to_srgb(&color), [51, 102, 153, 255]);
        // Every cut of a real profile is read or passed over, never a panic.
        for length in (1..p3.len()).step_by(11) {
            let colors = Colors::default().with_profile("bad", &p3[..length]);
            colors.to_srgb(&color);
        }
        // A profile for red, green and blue cannot convert a grey.
        let colors = Colors::default().with_profile("gg22", &p3);
        let grey = colors.to_srgb(&gray(0.5, Some("gg22")));
        assert!(grey[0].abs_diff(128) <= 2);
    }
}
