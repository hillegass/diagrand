//! Palettes: a few colours, chosen to go together, with a name.
//!
//! A palette is not part of a document. It is what a person picks colours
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
//! It holds colours with no opacity. A file is data like any other: it is
//! read with caps on how much is taken, and nothing in it is trusted to be
//! fit to print.

/// The most colours taken from a file. More are passed over.
pub const MOST_COLOURS: usize = 256;

/// The most characters kept of a name, a palette's or a colour's.
const MOST_NAME: usize = 64;

/// The largest file read as a palette, in bytes.
pub const LARGEST_FILE: u64 = 256 * 1024;

/// One colour of a palette.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Swatch {
    /// What the colour is called, if anything: `Light gray`.
    pub name: String,
    /// Red, green and blue in sRGB.
    pub rgb: [u8; 3],
}

impl Swatch {
    /// The colour as `set` takes it: `#RRGGBB`.
    pub fn hex(&self) -> String {
        let [red, green, blue] = self.rgb;
        format!("#{red:02X}{green:02X}{blue:02X}")
    }
}

/// A named set of colours, in the order they are shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    pub name: String,
    pub colours: Vec<Swatch>,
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
    /// a diagram drawn in one can be turned into the other colour for
    /// colour.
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
            colours: neutrals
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

    /// Whether a colour is in the palette.
    pub fn has(&self, rgb: [u8; 3]) -> bool {
        self.colours.iter().any(|swatch| swatch.rgb == rgb)
    }

    /// Puts a colour at the end, if it is not there and there is room.
    /// Returns whether it was put there.
    pub fn add(&mut self, rgb: [u8; 3]) -> bool {
        if self.has(rgb) || self.colours.len() >= MOST_COLOURS {
            return false;
        }
        self.colours.push(Swatch {
            name: String::new(),
            rgb,
        });
        true
    }

    /// Takes a colour out. Returns whether it was there.
    pub fn remove(&mut self, rgb: [u8; 3]) -> bool {
        let before = self.colours.len();
        self.colours.retain(|swatch| swatch.rgb != rgb);
        self.colours.len() != before
    }

    /// Reads a GIMP palette. `called` is its name if the file gives none:
    /// the name of the file, usually.
    ///
    /// What is wanted of the file is little, since such files are written
    /// by many programs and by hand: the first line says what it is, and
    /// each line that begins with three numbers from 0 to 255 is a colour,
    /// with whatever follows them as its name. Everything else is passed
    /// over. A colour given twice is kept once.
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
            colours: Vec::new(),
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
            if palette.has(rgb) || palette.colours.len() >= MOST_COLOURS {
                continue;
            }
            // What is left of the line, with its spaces as they were.
            let name = words.collect::<Vec<_>>().join(" ");
            palette.colours.push(Swatch {
                // GIMP writes this for a colour with no name.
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
        if palette.colours.is_empty() {
            return Err("there are no colours in it".into());
        }
        Ok(palette)
    }

    /// The palette as a GIMP palette file.
    pub fn write(&self) -> String {
        let mut text = format!(
            "GIMP Palette\nName: {}\nColumns: {}\n#\n",
            tidy(&self.name),
            self.colours.len().clamp(1, 16)
        );
        for swatch in &self.colours {
            let [red, green, blue] = swatch.rgb;
            let name = tidy(&swatch.name);
            let name = if name.is_empty() { "Untitled" } else { &name };
            text.push_str(&format!("{red:3} {green:3} {blue:3}\t{name}\n"));
        }
        text
    }
}

#[cfg(test)]
mod tests {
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
        assert_eq!(soft.colours.len(), 11);
        assert_eq!(bold.colours.len(), 11);
        // White, light gray, dark gray, black and beige, in both.
        assert_eq!(soft.colours[..5], bold.colours[..5]);
        let called: Vec<&str> = soft.colours[..5].iter().map(|c| c.name.as_str()).collect();
        assert_eq!(
            called,
            ["White", "Light gray", "Dark gray", "Black", "Beige"]
        );
        // Then six hues: pale in the one, strong in the other. A pastel
        // has every part high; a strong colour has one part low.
        for (pale, strong) in soft.colours[5..].iter().zip(&bold.colours[5..]) {
            assert!(pale.rgb.iter().all(|part| *part >= 200), "{pale:?}");
            assert!(strong.rgb.iter().any(|part| *part <= 80), "{strong:?}");
        }
        // No colour twice in either.
        for palette in &standard {
            for swatch in &palette.colours {
                let times = palette
                    .colours
                    .iter()
                    .filter(|c| c.rgb == swatch.rgb)
                    .count();
                assert_eq!(times, 1, "{} {swatch:?}", palette.name);
            }
        }
        assert_eq!(soft.colours[5].hex(), "#F8CECC");
    }

    #[test]
    fn a_palette_written_is_the_palette_read() {
        for palette in Palette::standard() {
            let text = palette.write();
            assert!(text.starts_with("GIMP Palette\nName: "), "{text}");
            assert_eq!(Palette::parse(&text, "other").unwrap(), palette);
        }
        // A colour with no name comes back with none.
        let mut palette = Palette::standard().remove(0);
        assert!(palette.add([1, 2, 3]));
        assert!(!palette.add([1, 2, 3]), "a colour is in a palette once");
        assert_eq!(Palette::parse(&palette.write(), "").unwrap(), palette);
        assert!(palette.remove([1, 2, 3]));
        assert!(!palette.remove([1, 2, 3]));
    }

    #[test]
    fn a_palette_from_elsewhere_is_read_for_what_it_has() {
        // As GIMP and Inkscape write them, with what we do not use.
        let text = "GIMP Palette\r\nName: Acme Brand\r\nColumns: 4\r\n# The corporate colours\r\n\
                    \x20 0  82 155\tAcme blue\r\n255 184  28 Acme gold\r\n\r\n\
                    0 82 155 Blue again\r\n300 0 0 not a colour\r\n12 34\r\n\
                    128 128 128\r\n90 90 90 Untitled\r\n";
        let palette = Palette::parse(text, "acme").unwrap();
        assert_eq!(palette.name, "Acme Brand");
        let colours: Vec<(String, &str)> = palette
            .colours
            .iter()
            .map(|swatch| (swatch.hex(), swatch.name.as_str()))
            .collect();
        assert_eq!(
            colours,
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
                .contains("no colours")
        );
        // More colours than are taken, and names with what is not for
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
        assert_eq!(palette.colours.len(), MOST_COLOURS);
        assert_eq!(palette.name, "A[31mB");
        assert!(palette.colours.iter().all(|c| c.name.chars().count() <= 64));
        assert!(
            palette
                .colours
                .iter()
                .all(|c| !c.name.chars().any(char::is_control))
        );
    }
}
