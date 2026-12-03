//! An everyday name for any color, for a person to read: "Light Blue",
//! "Dark Green". The window says it beside a swatch, and the descriptions of
//! styles use it.

/// Colors with everyday names, each at about the middle of what the name
/// covers, in sRGB. [`color_name`] gives a color the name of whichever is
/// nearest.
const NAMED: [(&str, [u8; 3]); 25] = [
    ("Black", [0x00, 0x00, 0x00]),
    ("Dark Gray", [0x40, 0x40, 0x40]),
    ("Gray", [0x80, 0x80, 0x80]),
    ("Light Gray", [0xD8, 0xD8, 0xD8]),
    ("White", [0xFF, 0xFF, 0xFF]),
    ("Dark Red", [0x8B, 0x00, 0x00]),
    ("Red", [0xE0, 0x20, 0x20]),
    ("Light Red", [0xE8, 0x70, 0x70]),
    ("Pink", [0xF0, 0x90, 0xA8]),
    ("Light Pink", [0xF8, 0xD0, 0xD0]),
    ("Orange", [0xF0, 0x80, 0x20]),
    ("Light Orange", [0xFF, 0xDD, 0xB8]),
    ("Brown", [0x8B, 0x5A, 0x2B]),
    ("Yellow", [0xF5, 0xD0, 0x00]),
    ("Light Yellow", [0xFF, 0xF2, 0xC8]),
    ("Dark Green", [0x1E, 0x5A, 0x1E]),
    ("Green", [0x30, 0xA0, 0x30]),
    ("Light Green", [0xD0, 0xE8, 0xCC]),
    ("Teal", [0x20, 0x80, 0x80]),
    ("Dark Blue", [0x1A, 0x2A, 0x80]),
    ("Blue", [0x2F, 0x6F, 0xE0]),
    ("Light Blue", [0xD0, 0xE0, 0xF8]),
    ("Purple", [0x7A, 0x30, 0xA0]),
    ("Lavender", [0xDE, 0xD0, 0xEC]),
    ("Magenta", [0xD0, 0x20, 0xC0]),
];

/// An everyday name for a color, given in sRGB: "Dark Green", "Black",
/// "Light Blue". It is the name of the nearest of a score of colors as
/// the eye judges nearness (in OKLab, where equal distances look about
/// equally different), so it is a description and no more: two colors a
/// person would tell apart may well have the same name.
pub fn color_name(rgb: [u8; 3]) -> &'static str {
    let seen = oklab(rgb);
    // A name says the hue first: lightness counts for half as much, or a
    // bright pure green, much lighter than a middling one, is nearer yellow.
    let distance = |other: [f64; 3]| {
        let lightness = (seen[0] - other[0]) * 0.5;
        lightness * lightness
            + (seen[1] - other[1]) * (seen[1] - other[1])
            + (seen[2] - other[2]) * (seen[2] - other[2])
    };
    NAMED
        .iter()
        .min_by(|a, b| distance(oklab(a.1)).total_cmp(&distance(oklab(b.1))))
        .map_or("", |(name, _)| name)
}

/// A color in OKLab: lightness and two axes of hue, from sRGB.
fn oklab([red, green, blue]: [u8; 3]) -> [f64; 3] {
    // sRGB to light as it is, then to the cone responses, then to OKLab
    // (Björn Ottosson's matrices).
    let linear = |part: u8| {
        let part = f64::from(part) / 255.0;
        if part <= 0.04045 {
            part / 12.92
        } else {
            ((part + 0.055) / 1.055).powf(2.4)
        }
    };
    let (r, g, b) = (linear(red), linear(green), linear(blue));
    let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
    let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
    let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
    [
        0.210_454_255_3 * l + 0.793_617_785 * m - 0.004_072_046_8 * s,
        1.977_998_495_1 * l - 2.428_592_205 * m + 0.450_593_709_9 * s,
        0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766 * s,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_color_has_an_everyday_name() {
        // The named colors themselves, and others near them.
        for (name, rgb) in NAMED {
            assert_eq!(color_name(rgb), name);
        }
        for (hex, name) in [
            ("#000000", "Black"),
            ("#FFFFFF", "White"),
            ("#006400", "Dark Green"),
            ("#00FF00", "Green"),
            ("#C00000", "Red"),
            ("#990000", "Dark Red"),
            ("#000080", "Dark Blue"),
            ("#808080", "Gray"),
            ("#FFA500", "Orange"),
            // The pale fills of flow.graffle, which are what diagrams use.
            ("#D5E8D4", "Light Green"),
            ("#FFF2CC", "Light Yellow"),
            ("#DAE8FC", "Light Blue"),
            ("#F8CECC", "Light Pink"),
            ("#E1D5E7", "Lavender"),
            ("#E06666", "Light Red"),
            // The light grays and the peach of the palettes that come with
            // the program.
            ("#E6E6E6", "Light Gray"),
            ("#FFE6CC", "Light Orange"),
            ("#EEEEEE", "White"),
        ] {
            let digits = hex.trim_start_matches('#');
            let part = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).unwrap();
            assert_eq!(color_name([part(0), part(2), part(4)]), name, "{hex}");
        }
    }
}
