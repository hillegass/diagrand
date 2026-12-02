//! Palettes: a few colors, chosen to go together, with a name.
//!
//! A palette is not part of a document. It is what a person picks colors
//! from while drawing, so that a diagram, or all of a company's diagrams,
//! keep to one set. Two come with the program ([`Palette::standard`]); the
//! rest are files.
//!
//! The file is a GIMP palette (`.gpl`), which GIMP, Inkscape, Krita and
//! many other programs read and write, so that a palette a company already
//! has can be loaded as it is, and one made here can be used elsewhere:
//!
//! ```text
//! GIMP Palette
//! Name: Soft
//! Columns: 11
//! #
//! 255 255 255  White
//! 230 230 230  Light gray
//! ```
//!
//! It holds colors with no opacity. A file is data like any other: it is
//! read with caps on how much is taken, and nothing in it is trusted to be
//! fit to print.

/// The most colors taken from a file. More are passed over.
pub const MOST_COLORS: usize = 256;

/// The most characters kept of a name, a palette's or a color's.
const MOST_NAME: usize = 64;

/// The largest file read as a palette, in bytes.
pub const LARGEST_FILE: u64 = 256 * 1024;

/// One color of a palette.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Swatch {
    /// What the color is called, if anything: `Light gray`.
    pub name: String,
    /// Red, green and blue in sRGB.
    pub rgb: [u8; 3],
}

impl Swatch {
    /// The color as `set` takes it: `#RRGGBB`.
    pub fn hex(&self) -> String {
        let [red, green, blue] = self.rgb;
        format!("#{red:02X}{green:02X}{blue:02X}")
    }
}

/// A named set of colors, in the order they are shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    pub name: String,
    pub colors: Vec<Swatch>,
}

/// A name cut to a length that fits a button, with nothing in it that is
/// not for showing: no control characters, and none of those that turn
/// the direction of the text round it, since the window shows a name as
/// it is.
fn tidy(name: &str) -> String {
    let turns = |c: char| matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    name.chars()
        .filter(|c| !c.is_control() && !turns(*c))
        .take(MOST_NAME)
        .collect::<String>()
        .trim()
        .to_owned()
}

impl Palette {
    /// The palettes that come with the program: `Soft` and `Bold`. Both
    /// begin with the same white, greys, black and beige, and go on with
    /// the same six hues, pale in the one and strong in the other, so that
    /// a diagram drawn in one can be turned into the other color for
    /// color.
    pub fn standard() -> Vec<Self> {
        let neutrals = [
            ("White", [255, 255, 255]),
            ("Light gray", [230, 230, 230]),
            ("Dark gray", [102, 102, 102]),
            ("Black", [0, 0, 0]),
            ("Beige", [245, 240, 225]),
        ];
        let soft = [
            ("Pink", [248, 206, 204]),
            ("Peach", [255, 230, 204]),
            ("Yellow", [255, 242, 204]),
            ("Green", [213, 232, 212]),
            ("Blue", [218, 232, 252]),
            ("Lavender", [225, 213, 231]),
        ];
        let bold = [
            ("Red", [224, 49, 49]),
            ("Orange", [240, 140, 0]),
            ("Yellow", [255, 212, 59]),
            ("Green", [47, 158, 68]),
            ("Blue", [25, 113, 194]),
            ("Purple", [112, 72, 232]),
        ];
        let made = |name: &str, hues: [(&str, [u8; 3]); 6]| Self {
            name: name.to_owned(),
            colors: neutrals
                .into_iter()
                .chain(hues)
                .map(|(name, rgb)| Swatch {
                    name: name.to_owned(),
                    rgb,
                })
                .collect(),
        };
        vec![made("Soft", soft), made("Bold", bold)]
    }

    /// Whether a color is in the palette.
    pub fn has(&self, rgb: [u8; 3]) -> bool {
        self.colors.iter().any(|swatch| swatch.rgb == rgb)
    }

    /// Puts a color at the end, if it is not there and there is room.
    /// Returns whether it was put there.
    pub fn add(&mut self, rgb: [u8; 3]) -> bool {
        if self.has(rgb) || self.colors.len() >= MOST_COLORS {
            return false;
        }
        self.colors.push(Swatch {
            name: String::new(),
            rgb,
        });
        true
    }

    /// Takes a color out. Returns whether it was there.
    pub fn remove(&mut self, rgb: [u8; 3]) -> bool {
        let before = self.colors.len();
        self.colors.retain(|swatch| swatch.rgb != rgb);
        self.colors.len() != before
    }

    /// Reads a GIMP palette. `called` is its name if the file gives none:
    /// the name of the file, usually.
    ///
    /// What is wanted of the file is little, since such files are written
    /// by many programs and by hand: the first line says what it is, and
    /// each line that begins with three numbers from 0 to 255 is a color,
    /// with whatever follows them as its name. Everything else is passed
    /// over. A color given twice is kept once.
    pub fn parse(text: &str, called: &str) -> Result<Self, String> {
        let mut lines = text.lines();
        let first = lines.next().unwrap_or_default();
        if !first
            .trim_start_matches('\u{feff}')
            .trim()
            .eq_ignore_ascii_case("GIMP Palette")
        {
            return Err(
                "it is not a GIMP palette: the first line of one says \"GIMP Palette\"".into(),
            );
        }
        let mut palette = Self {
            name: tidy(called),
            colors: Vec::new(),
        };
        for line in lines {
            let line = line.trim();
            if let Some(name) = line.strip_prefix("Name:") {
                let name = tidy(name);
                if !name.is_empty() {
                    palette.name = name;
                }
                continue;
            }
            let mut words = line.split_whitespace();
            let mut part = || words.next().and_then(|word| word.parse::<u8>().ok());
            let (Some(red), Some(green), Some(blue)) = (part(), part(), part()) else {
                continue;
            };
            let rgb = [red, green, blue];
            if palette.has(rgb) || palette.colors.len() >= MOST_COLORS {
                continue;
            }
            // What is left of the line, with its spaces as they were.
            let name = words.collect::<Vec<_>>().join(" ");
            palette.colors.push(Swatch {
                // GIMP writes this for a color with no name.
                name: if name == "Untitled" {
                    String::new()
                } else {
                    tidy(&name)
                },
                rgb,
            });
        }
        if palette.name.is_empty() {
            palette.name = "Palette".into();
        }
        if palette.colors.is_empty() {
            return Err("there are no colors in it".into());
        }
        Ok(palette)
    }

    /// The palette as a GIMP palette file.
    pub fn write(&self) -> String {
        let mut text = format!(
            "GIMP Palette\nName: {}\nColumns: {}\n#\n",
            tidy(&self.name),
            self.colors.len().clamp(1, 16)
        );
        for swatch in &self.colors {
            let [red, green, blue] = swatch.rgb;
            let name = tidy(&swatch.name);
            let name = if name.is_empty() { "Untitled" } else { &name };
            text.push_str(&format!("{red:3} {green:3} {blue:3}\t{name}\n"));
        }
        text
    }
}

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

    use super::*;

    #[test]
    fn the_standard_palettes_share_their_neutrals_and_differ_in_their_hues() {
        let standard = Palette::standard();
        let names: Vec<&str> = standard
            .iter()
            .map(|palette| palette.name.as_str())
            .collect();
        assert_eq!(names, ["Soft", "Bold"]);
        let (soft, bold) = (&standard[0], &standard[1]);
        assert_eq!(soft.colors.len(), 11);
        assert_eq!(bold.colors.len(), 11);
        // White, light gray, dark gray, black and beige, in both.
        assert_eq!(soft.colors[..5], bold.colors[..5]);
        let called: Vec<&str> = soft.colors[..5].iter().map(|c| c.name.as_str()).collect();
        assert_eq!(
            called,
            ["White", "Light gray", "Dark gray", "Black", "Beige"]
        );
        // Then six hues: pale in the one, strong in the other. A pastel
        // has every part high; a strong color has one part low.
        for (pale, strong) in soft.colors[5..].iter().zip(&bold.colors[5..]) {
            assert!(pale.rgb.iter().all(|part| *part >= 200), "{pale:?}");
            assert!(strong.rgb.iter().any(|part| *part <= 80), "{strong:?}");
        }
        // No color twice in either.
        for palette in &standard {
            for swatch in &palette.colors {
                let times = palette
                    .colors
                    .iter()
                    .filter(|c| c.rgb == swatch.rgb)
                    .count();
                assert_eq!(times, 1, "{} {swatch:?}", palette.name);
            }
        }
        assert_eq!(soft.colors[5].hex(), "#F8CECC");
    }

    #[test]
    fn a_palette_written_is_the_palette_read() {
        for palette in Palette::standard() {
            let text = palette.write();
            assert!(text.starts_with("GIMP Palette\nName: "), "{text}");
            assert_eq!(Palette::parse(&text, "other").unwrap(), palette);
        }
        // A color with no name comes back with none.
        let mut palette = Palette::standard().remove(0);
        assert!(palette.add([1, 2, 3]));
        assert!(!palette.add([1, 2, 3]), "a color is in a palette once");
        assert_eq!(Palette::parse(&palette.write(), "").unwrap(), palette);
        assert!(palette.remove([1, 2, 3]));
        assert!(!palette.remove([1, 2, 3]));
    }

    #[test]
    fn a_palette_from_elsewhere_is_read_for_what_it_has() {
        // As GIMP and Inkscape write them, with what we do not use.
        let text = "GIMP Palette\r\nName: Acme Brand\r\nColumns: 4\r\n# The corporate colors\r\n\
                    \x20 0  82 155\tAcme blue\r\n255 184  28 Acme gold\r\n\r\n\
                    0 82 155 Blue again\r\n300 0 0 not a color\r\n12 34\r\n\
                    128 128 128\r\n90 90 90 Untitled\r\n";
        let palette = Palette::parse(text, "acme").unwrap();
        assert_eq!(palette.name, "Acme Brand");
        let colors: Vec<(String, &str)> = palette
            .colors
            .iter()
            .map(|swatch| (swatch.hex(), swatch.name.as_str()))
            .collect();
        assert_eq!(
            colors,
            [
                ("#00529B".to_owned(), "Acme blue"),
                ("#FFB81C".to_owned(), "Acme gold"),
                ("#808080".to_owned(), ""),
                ("#5A5A5A".to_owned(), ""),
            ]
        );
        // With no name of its own, it is called what it was said to be.
        let unnamed = Palette::parse("GIMP Palette\n1 2 3\n", "from-a-file").unwrap();
        assert_eq!(unnamed.name, "from-a-file");
    }

    #[test]
    fn what_is_not_a_palette_is_refused_and_too_much_is_cut() {
        assert!(Palette::parse("", "x").is_err());
        assert!(Palette::parse("<html>", "x").is_err());
        assert!(
            Palette::parse("GIMP Palette\nName: Empty\n#\n", "x")
                .unwrap_err()
                .contains("no colors")
        );
        // More colors than are taken, and names with what is not for
        // showing.
        let mut text = String::from("GIMP Palette\nName: A\u{1b}[31mB\u{7}\u{202e}\n");
        for index in 0..1000_u32 {
            text.push_str(&format!(
                "{} {} {} c\u{0}{}\n",
                index % 256,
                index / 256,
                7,
                "n".repeat(500)
            ));
        }
        let palette = Palette::parse(&text, "x").unwrap();
        assert_eq!(palette.colors.len(), MOST_COLORS);
        assert_eq!(palette.name, "A[31mB");
        assert!(palette.colors.iter().all(|c| c.name.chars().count() <= 64));
        assert!(
            palette
                .colors
                .iter()
                .all(|c| !c.name.chars().any(char::is_control))
        );
    }
}
