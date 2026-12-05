//! The sheet brands are edited on (the owner's design, 5 December 2026): a
//! list of every brand the program has; the one chosen as its text, TOML,
//! in a plain field; under that what is to be said of the text as typed,
//! what is wrong with it where it cannot be read and otherwise such things
//! as a font the machine has not; and beside it a specimen of the brand as
//! the text now reads, its colors on its background, its fonts each set in
//! itself, its styles each with a picture, and a small diagram drawn in it.
//! Along its foot: Discard Changes, Overwrite Old Version, Save as a New
//! Brand…, dimmed until they would do something, and Done.
//!
//! The brands are the program's, so what is done here is carried out in
//! `App`; what is being typed is the window's (`Win::brand_sheet`).

use diagrand_engine::brand::{Brand, SPECIMEN, StyleFor};
use diagrand_engine::shown::fit_to_show;

use super::*;

impl App {
    /// Does something on the sheet brands are edited on, in a window.
    pub(crate) fn brands_do(&mut self, id: WindowId, what: BrandsDo) {
        match what {
            BrandsDo::Open => {
                let index = self.win(id).map_or(0, |win| win.brand.current);
                self.take_up_brand(id, index);
            }
            BrandsDo::Pick(index) => {
                let Some(name) = self.brands.get(index).map(|brand| brand.name.clone()) else {
                    return;
                };
                let Some(sheet) = self.win(id).and_then(|win| win.brand_sheet.as_mut()) else {
                    return;
                };
                if sheet.name == name {
                    return;
                }
                if sheet.changed() {
                    // What is to be done with the changes is asked first.
                    sheet.naming = None;
                    sheet.leaving = Some(BrandLeave::To(name));
                } else {
                    self.take_up_brand(id, index);
                }
            }
            BrandsDo::Close => {
                let Some(win) = self.win(id) else {
                    return;
                };
                let Some(sheet) = &mut win.brand_sheet else {
                    return;
                };
                if sheet.naming.is_some() || sheet.leaving.is_some() || sheet.deleting {
                    // Escape gives up what is being asked before it puts
                    // the sheet away.
                    sheet.naming = None;
                    sheet.leaving = None;
                    sheet.deleting = false;
                } else if sheet.changed() {
                    sheet.leaving = Some(BrandLeave::Close);
                } else {
                    win.put_brand_sheet_away();
                }
            }
            BrandsDo::Stay => {
                if let Some(sheet) = self.win(id).and_then(|win| win.brand_sheet.as_mut()) {
                    sheet.naming = None;
                    sheet.leaving = None;
                    sheet.deleting = false;
                }
            }
            BrandsDo::Show(place) => {
                if self.win(id).is_some_and(|win| win.brand_go(place)) {
                    // The field has the keys, so that what is selected in
                    // it shows and can be typed over; and is not given
                    // them as a field for a name is, all of it selected.
                    self.focuses
                        .ask_as_it_is(id, WindowSetting::BrandText.name());
                }
            }
            BrandsDo::Rename => {
                if let Some(sheet) = self.win(id).and_then(|win| win.brand_sheet.as_mut()) {
                    sheet.naming = Some(sheet.name.clone());
                    sheet.renaming = true;
                    sheet.deleting = false;
                    sheet.failed = None;
                    self.focuses.ask(id, WindowSetting::BrandName.name());
                }
            }
            BrandsDo::RenameTo => {
                let Some((old, name)) = self.win(id).and_then(|win| {
                    let name = win.brand_name_now()?;
                    Some((win.brand_sheet.as_ref()?.name.clone(), name))
                }) else {
                    return;
                };
                let renamed = match self.brands.shown().names.iter().position(|had| *had == old) {
                    Some(index) => self.brands.rename(index, &name),
                    None => Err(format!("there is no brand called {old:?} any longer")),
                };
                let now = renamed
                    .as_ref()
                    .ok()
                    .and_then(|at| self.brands.get(*at))
                    .map(|brand| brand.name.clone());
                if let Some(win) = self.win(id) {
                    if let Some(sheet) = &mut win.brand_sheet {
                        match (renamed, now) {
                            (Ok(_), Some(now)) => {
                                // The brand as kept has the new name, and
                                // what is typed and not kept has it too;
                                // it is still not kept.
                                for text in [&mut sheet.was, &mut sheet.text] {
                                    if let Ok(named) = crate::brands::named(text, &now) {
                                        *text = named;
                                    }
                                }
                                sheet.name = now;
                                sheet.naming = None;
                                sheet.renaming = false;
                                sheet.failed = None;
                            }
                            (Err(why), _) => sheet.failed = Some(why),
                            (Ok(_), None) => {}
                        }
                    }
                    win.brand_read(false);
                }
            }
            BrandsDo::Delete => {
                if let Some(sheet) = self.win(id).and_then(|win| win.brand_sheet.as_mut()) {
                    sheet.deleting = true;
                    sheet.naming = None;
                    sheet.leaving = None;
                    sheet.failed = None;
                }
            }
            BrandsDo::DeleteGo => {
                let Some(name) = self
                    .win(id)
                    .and_then(|win| win.brand_sheet.as_ref())
                    .filter(|sheet| sheet.deleting)
                    .map(|sheet| sheet.name.clone())
                else {
                    return;
                };
                let at = self
                    .brands
                    .shown()
                    .names
                    .iter()
                    .position(|had| *had == name);
                match at.map_or(Ok(()), |index| self.brands.delete(index)) {
                    // The one that was after it is taken up, or the last.
                    Ok(()) => {
                        let left = self.brands.shown().names.len();
                        self.take_up_brand(id, at.unwrap_or(0).min(left.saturating_sub(1)));
                    }
                    Err(why) => {
                        if let Some(sheet) = self.win(id).and_then(|win| win.brand_sheet.as_mut()) {
                            sheet.failed = Some(why);
                            sheet.deleting = false;
                        }
                    }
                }
            }
            BrandsDo::Discard => {
                if let Some(win) = self.win(id) {
                    if let Some(sheet) = &mut win.brand_sheet {
                        sheet.text = sheet.was.clone();
                        sheet.failed = None;
                    }
                    win.brand_read(false);
                }
                self.leave_brand(id);
            }
            BrandsDo::Original => {
                if let Some(win) = self.win(id) {
                    if let Some(sheet) = &mut win.brand_sheet
                        && let Some(original) = Brand::standard_text(&sheet.name)
                    {
                        original.clone_into(&mut sheet.text);
                        sheet.failed = None;
                    }
                    win.brand_read(false);
                }
            }
            BrandsDo::Overwrite => {
                let Some((name, text)) = self
                    .win(id)
                    .and_then(|win| win.brand_sheet.as_ref())
                    .map(|sheet| (sheet.name.clone(), sheet.text.clone()))
                else {
                    return;
                };
                let kept = match self
                    .brands
                    .shown()
                    .names
                    .iter()
                    .position(|had| *had == name)
                {
                    Some(index) => self.brands.overwrite(index, &text),
                    None => Err(format!("there is no brand called {name:?} any longer")),
                };
                let done = kept.is_ok();
                if let Some(sheet) = self.win(id).and_then(|win| win.brand_sheet.as_mut()) {
                    match kept {
                        Ok(()) => {
                            sheet.was = text;
                            sheet.failed = None;
                        }
                        Err(why) => {
                            sheet.failed = Some(why);
                            sheet.leaving = None;
                        }
                    }
                }
                if done {
                    self.leave_brand(id);
                }
            }
            BrandsDo::Name => {
                if let Some(sheet) = self.win(id).and_then(|win| win.brand_sheet.as_mut()) {
                    sheet.naming = Some(String::new());
                    sheet.renaming = false;
                    sheet.deleting = false;
                    sheet.failed = None;
                    self.focuses.ask(id, WindowSetting::BrandName.name());
                }
            }
            BrandsDo::SaveNew => {
                let Some((name, text)) = self.win(id).and_then(|win| {
                    let name = win.brand_name_now()?;
                    Some((name, win.brand_sheet.as_ref()?.text.clone()))
                }) else {
                    return;
                };
                match self.brands.save_new(&name, &text) {
                    Ok((at, _)) => {
                        // The window takes up the new brand, unless it was
                        // on its way somewhere else.
                        let going = self
                            .win(id)
                            .and_then(|win| win.brand_sheet.as_mut())
                            .and_then(|sheet| {
                                // What was typed is kept: nothing is left
                                // to ask about.
                                sheet.was = sheet.text.clone();
                                sheet.naming = None;
                                sheet.leaving.clone()
                            });
                        match going {
                            Some(_) => self.leave_brand(id),
                            None => self.take_up_brand(id, at),
                        }
                    }
                    Err(why) => {
                        if let Some(sheet) = self.win(id).and_then(|win| win.brand_sheet.as_mut()) {
                            sheet.failed = Some(why);
                        }
                    }
                }
            }
        }
        // Every window offers the brands as they now are.
        self.settle();
    }

    /// Goes on to wherever the sheet was going when it asked what to do
    /// with the changes: another brand, or away. Nowhere, if it had not
    /// asked.
    fn leave_brand(&mut self, id: WindowId) {
        let going = self
            .win(id)
            .and_then(|win| win.brand_sheet.as_mut())
            .and_then(|sheet| sheet.leaving.take());
        match going {
            Some(BrandLeave::To(name)) => {
                if let Some(index) = self
                    .brands
                    .shown()
                    .names
                    .iter()
                    .position(|had| *had == name)
                {
                    self.take_up_brand(id, index);
                }
            }
            Some(BrandLeave::Close) => {
                if let Some(win) = self.win(id) {
                    win.put_brand_sheet_away();
                }
            }
            None => {}
        }
    }

    /// Puts a brand on the sheet, by its place among them, as its text.
    pub(crate) fn take_up_brand(&mut self, id: WindowId, index: usize) {
        let (Some(text), Some(brand)) =
            (self.brands.text_of(index), self.brands.get(index).cloned())
        else {
            return;
        };
        let Some(win) = self.win(id) else {
            return;
        };
        win.brand_sheet = Some(BrandSheet {
            name: brand.name.clone(),
            was: text.clone(),
            text,
            wrong: None,
            shown: Arc::new(brand),
            pictures: Arc::default(),
            remarks: Vec::new(),
            places: diagrand_engine::brand::Places::default(),
            go: None,
            renaming: false,
            deleting: false,
            sample: None,
            asked: 0,
            naming: None,
            leaving: None,
            failed: None,
        });
        win.brand_read(true);
    }
}

impl Win {
    /// Something was typed in the brand's text: it is read at once, and
    /// the specimen follows where it can be read.
    pub(crate) fn brand_typed(&mut self, text: String) {
        let Some(sheet) = &mut self.brand_sheet else {
            return;
        };
        if sheet.text == text {
            return;
        }
        sheet.text = text;
        sheet.failed = None;
        self.brand_read(false);
    }

    /// Reads the brand's text as it now is: what is wrong with it, or what
    /// is worth remarking on; and where it reads as another brand than the
    /// specimen shows (or `fresh` says the brand was just taken up), the
    /// specimen is of that from now on and its diagram asked for.
    pub(crate) fn brand_read(&mut self, fresh: bool) {
        let Some(sheet) = &mut self.brand_sheet else {
            return;
        };
        match Brand::parse(&sheet.text, &sheet.name) {
            Ok(brand) => {
                sheet.wrong = None;
                sheet.remarks = Brand::remarks(&sheet.text, &mut |family| {
                    crate::choices::is_installed(family)
                });
                sheet.places = Brand::places(&sheet.text);
                if !fresh && brand == *sheet.shown {
                    return;
                }
                sheet.shown = Arc::new(brand);
                sheet.pictures = crate::choices::style_pictures(&sheet.shown);
                self.samples += 1;
                sheet.asked = self.samples;
                let request = Request::BrandSample {
                    brand: sheet.shown.clone(),
                    serial: self.samples,
                };
                self.send(request);
            }
            Err(why) => {
                // The line the fault is on, and what the line says: the
                // field has no numbers down its side.
                let at = Brand::wrong_line(&sheet.text).and_then(|line| {
                    let words = sheet.text.lines().nth(line - 1)?.trim();
                    Some(if words.is_empty() {
                        format!("Line {line}: ")
                    } else {
                        format!("Line {line}, {:?}: ", fit_to_show(words, 40))
                    })
                });
                sheet.wrong = Some(format!("{}{why}", at.unwrap_or_default()));
                sheet.remarks.clear();
            }
        }
    }

    /// Has the lines of the text that something on the sheet is about
    /// selected and brought into sight (the owner's wish, 5 December 2026:
    /// a press on an error, or on a color in the specimen, selects its
    /// lines in the file). Returns whether there are such lines: none for
    /// a remark with no place, for text written otherwise than a brand's
    /// file is, or, but for the fault itself, while the text cannot be
    /// read, the places known being those of the text that last could be.
    pub(crate) fn brand_go(&mut self, place: BrandPlace) -> bool {
        let Some(sheet) = &mut self.brand_sheet else {
            return false;
        };
        let lines = match place {
            BrandPlace::Fault => Brand::wrong_line(&sheet.text).map(|line| (line, line)),
            _ if sheet.wrong.is_some() => None,
            BrandPlace::Remark(at) => sheet.remarks.get(at).and_then(|remark| remark.lines),
            BrandPlace::Background => sheet.places.background,
            BrandPlace::Color(at) => sheet.places.colors.get(at).copied().flatten(),
            BrandPlace::Font(at) => sheet.places.fonts.get(at).copied().flatten(),
            BrandPlace::Style(at) => sheet.places.styles.get(at).copied().flatten(),
        };
        let Some((first, last)) = lines.filter(|(first, last)| 1 <= *first && first <= last) else {
            return false;
        };
        // Where those lines begin and end in the text, the end of the last
        // without what ends the line.
        let mut begins = vec![0];
        begins.extend(sheet.text.match_indices('\n').map(|(at, _)| at + 1));
        let (Some(&start), Some(&last_begins)) = (begins.get(first - 1), begins.get(last - 1))
        else {
            return false;
        };
        let end = sheet.text[last_begins..]
            .find('\n')
            .map_or(sheet.text.len(), |length| last_begins + length);
        let end = if sheet.text[..end].ends_with('\r') {
            end - 1
        } else {
            end
        };
        // Numbered with the samples, so that no two askings are alike.
        self.samples += 1;
        sheet.go = Some(BrandGo {
            serial: self.samples,
            start,
            end: end.max(start),
            first: first - 1,
            last: last - 1,
            lines: begins.len(),
        });
        true
    }

    /// The name a new brand is to have, as it stands in its field: what is
    /// being typed there, or else what was last given.
    pub(crate) fn brand_name_now(&self) -> Option<String> {
        let given = self.brand_sheet.as_ref()?.naming.as_ref()?;
        Some(match &self.keys {
            Keys::Field(Field {
                name,
                draft: Some(draft),
            }) if *name == WindowSetting::BrandName.name() => draft.trim().to_owned(),
            _ => given.clone(),
        })
    }

    /// Puts the sheet away. The keys are the commands' again, whichever
    /// of its fields had them.
    fn put_brand_sheet_away(&mut self) {
        self.brand_sheet = None;
        if matches!(
            &self.keys,
            Keys::Field(field) if matches!(
                WindowSetting::of(field.name),
                Some(WindowSetting::BrandText | WindowSetting::BrandName)
            )
        ) {
            self.keys = Keys::Commands;
        }
    }
}

/// How wide the list of brands, the text and the specimen are, and how
/// tall all three; how tall the remarks under the text are.
const LIST: f64 = 140.0;
const EDITOR: f64 = 360.0;
const SPECIMEN_WIDTH: f64 = 300.0;
const TALL: f64 = 440.0;
const REMARKS: f64 = 96.0;
const BETWEEN_COLUMNS: f64 = 10.0;

/// The room round the edge of the sheet, which its width counts.
const PADDING: f64 = 16.0;

/// The red what is wrong is said in.
const WRONG: xilem::Color = xilem::Color::from_rgb8(0xB0, 0x24, 0x24);

/// The sheet brands are edited on, over a veil, if it is up.
pub(crate) fn brands_sheet(win: &Win) -> Option<Box<xilem::AnyWidgetView<App, ()>>> {
    use xilem::masonry::parley::{FontFamily, GenericFamily};
    use xilem::masonry::widgets::InsertNewline;
    let sheet = win.brand_sheet.as_ref()?;
    let id = win.id;
    let doing = move |what: BrandsDo| move |app: &mut App| app.run(id, Command::Brands(what));
    let readable = sheet.wrong.is_none();
    let changed = sheet.changed();
    // Under another name it is another brand, to be kept as a new one.
    let renamed = readable && sheet.shown.name != sheet.name;

    // Every brand the program has; the one taken up on a band of grey.
    let names: Vec<_> = win
        .brand
        .names
        .iter()
        .enumerate()
        .map(|(index, name)| {
            tree_row(
                None,
                fit_to_show(name, 40),
                *name == sheet.name,
                false,
                doing(BrandsDo::Pick(index)),
            )
        })
        .collect();
    let list = sized_box(
        portal(
            sized_box(
                flex_col(names)
                    .cross_axis_alignment(CrossAxisAlignment::Stretch)
                    .gap(Length::const_px(0.0)),
            )
            .fixed_width(Length::const_px(LIST - 2.0)),
        )
        .constrain_horizontal(true),
    )
    .fixed_width(Length::const_px(LIST))
    .fixed_height(Length::const_px(TALL))
    .background_color(colors::PANEL)
    .border(colors::CONTROL_EDGE, Length::const_px(1.0));

    // Its text, in a field of several lines that scrolls, set in a font
    // whose letters are all of a width.
    let typed = move |app: &mut App, text: String| {
        if let Some(win) = app.win(id) {
            win.brand_typed(text);
        }
    };
    let focus = move |app: &mut App, inside: bool| {
        if let Some(win) = app.win(id) {
            win.field_focus(WindowSetting::BrandText.name(), inside);
        }
    };
    let field = focus_watch(
        text_input(sheet.text.clone(), typed)
            .text_size(12.0)
            .font(FontFamily::from(GenericFamily::Monospace))
            .insert_newline(InsertNewline::OnEnter),
        focus,
    )
    .label(WindowSetting::BrandText.name())
    // The place of each edit is brought into sight, which the toolkit's
    // field does not do for itself; and so are the lines something on the
    // sheet is about, when it is pressed, which are selected too.
    .following(sheet.text.clone())
    .selecting(sheet.go.map(|go| (go.serial, go.start, go.end)));
    let band = sheet.go.map(|go| {
        // With a line above and a line below.
        let lines = go.lines.max(1) as f64;
        (
            go.serial,
            (go.first as f64 - 1.0) / lines,
            (go.last as f64 + 2.0) / lines,
        )
    });
    let editor = sized_box(
        diagrand_ui_kit::scrolling(field)
            .must_fill(true)
            .showing(band),
    )
    .fixed_width(Length::const_px(EDITOR))
    .fixed_height(Length::const_px(TALL - REMARKS - BETWEEN_COLUMNS))
    .border(colors::CONTROL_EDGE, Length::const_px(1.0));

    // What is to be said of the text as typed (the owner's wish, 5
    // December 2026: a place to say such things as `"Foodlle" is not a
    // font on your system`): why it was not kept, what is wrong with it
    // where it cannot be read, and otherwise whatever is worth remarking
    // on. What it says may quote the text, and is shown as anything from
    // a file is.
    let say = |words: &str, color: xilem::Color| {
        diagrand_ui_kit::elided_label(fit_to_show(words, 240), crate::rows::TEXT, color).wraps(true)
    };
    // A press on one that is about some lines of the text selects them.
    let pressed = move |place: Option<BrandPlace>| {
        move |app: &mut App, _: diagrand_ui_kit::Pressed| {
            if let Some(place) = place {
                app.run(id, Command::Brands(BrandsDo::Show(place)));
            }
        }
    };
    let mut said = Vec::new();
    if let Some(why) = &sheet.failed {
        said.push(press_watch(
            say(&format!("Not done: {why}."), WRONG),
            pressed(None),
        ));
    }
    if let Some(why) = &sheet.wrong {
        said.push(press_watch(
            say(&format!("Cannot be read. {why}"), WRONG),
            pressed(Some(BrandPlace::Fault)),
        ));
    }
    if renamed {
        said.push(press_watch(
            say(
                &format!(
                    "Its name is now {:?}: it can be kept as a new brand, not in place of {:?}.",
                    sheet.shown.name, sheet.name
                ),
                colors::TEXT,
            ),
            pressed(None),
        ));
    }
    said.extend(sheet.remarks.iter().enumerate().map(|(at, remark)| {
        press_watch(
            say(&remark.words, colors::TEXT),
            pressed(remark.lines.map(|_| BrandPlace::Remark(at))),
        )
    }));
    if said.is_empty() {
        said.push(press_watch(
            say("Nothing to remark on.", colors::DIM),
            pressed(None),
        ));
    }
    let remarks = sized_box(
        portal(
            sized_box(
                flex_col(said)
                    .cross_axis_alignment(CrossAxisAlignment::Stretch)
                    .gap(Length::const_px(4.0)),
            )
            .fixed_width(Length::const_px(EDITOR - 24.0))
            .padding(Length::const_px(6.0)),
        )
        .constrain_horizontal(true),
    )
    .fixed_width(Length::const_px(EDITOR))
    .fixed_height(Length::const_px(REMARKS))
    .background_color(colors::PANEL)
    .border(colors::CONTROL_EDGE, Length::const_px(1.0));
    let middle = flex_col((editor, remarks))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(Length::const_px(BETWEEN_COLUMNS));

    let specimen = specimen(id, sheet);

    // Along the foot: what to call a new brand, while that is asked; what
    // to do with the changes, while the sheet is on its way elsewhere; and
    // otherwise the three things that can be done with what was typed,
    // each dimmed until it would do something.
    let button = |words: &'static str, what: BrandsDo, enabled: bool| {
        xilem::view::button(label(words), doing(what)).disabled(!enabled)
    };
    let room = || xilem::view::FlexSpacer::Flex(1.0);
    let discard = button("Discard Changes", BrandsDo::Discard, changed);
    let overwrite = button(
        "Overwrite Old Version",
        BrandsDo::Overwrite,
        changed && readable && !renamed,
    );
    let save_new = button("Save as a New Brand…", BrandsDo::Name, readable);
    let foot = if sheet.deleting {
        // Taken away for good: asked first.
        Either::A(Either::A(flex_row((
            label(format!(
                "Delete {}? Its file is taken away, and cannot be had back.",
                fit_to_show(&sheet.name, 30)
            )),
            room(),
            text_button("Cancel", doing(BrandsDo::Stay)),
            xilem::view::button(
                label("Delete").color(colors::ON_STRONG),
                doing(BrandsDo::DeleteGo),
            )
            .background_color(WRONG),
        ))))
    } else if let Some(given) = &sheet.naming {
        Either::A(Either::B(flex_row((
            label(if sheet.renaming {
                format!("New name for {}:", fit_to_show(&sheet.name, 30))
            } else {
                "Name of the new brand:".to_owned()
            }),
            sized_box(typed_field(
                win,
                WindowSetting::BrandName.name(),
                given.clone(),
                220.0,
            ))
            .fixed_width(Length::const_px(220.0)),
            room(),
            text_button("Cancel", doing(BrandsDo::Stay)),
            xilem::view::button(
                label(if sheet.renaming { "Rename" } else { "Save" }).color(colors::ON_STRONG),
                doing(if sheet.renaming {
                    BrandsDo::RenameTo
                } else {
                    BrandsDo::SaveNew
                }),
            )
            .background_color(colors::ACCENT),
        ))))
    } else if sheet.leaving.is_some() {
        Either::B(Either::A(flex_row((
            label(format!(
                "{} has changes that are not kept.",
                fit_to_show(&sheet.name, 30)
            )),
            room(),
            discard,
            overwrite,
            save_new,
            text_button("Cancel", doing(BrandsDo::Stay)),
        ))))
    } else {
        // One that came with the program can be had back as it came.
        let original = Brand::standard_text(&sheet.name).map(|original| {
            button(
                "Restore Original",
                BrandsDo::Original,
                original != sheet.text,
            )
        });
        // One of the user's own can be given another name, or taken away.
        let own = original.is_none().then(|| {
            (
                button("Rename…", BrandsDo::Rename, true),
                button("Delete…", BrandsDo::Delete, true),
            )
        });
        Either::B(Either::B(flex_row((
            original,
            own,
            room(),
            discard,
            overwrite,
            save_new,
            text_button("Done", doing(BrandsDo::Close)),
        ))))
    };

    let whole = sized_box(
        flex_col((
            heading("Brands"),
            flex_row((list, middle, specimen)).gap(Length::const_px(BETWEEN_COLUMNS)),
            foot,
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::const_px(12.0)),
    )
    .fixed_width(Length::const_px(
        LIST + EDITOR + SPECIMEN_WIDTH + 2.0 * BETWEEN_COLUMNS + 2.0 * PADDING,
    ))
    .padding(Length::const_px(PADDING))
    .background_color(colors::BAR)
    .border(colors::CONTROL_EDGE, Length::const_px(1.0))
    .corner_radius(Length::const_px(10.0));
    Some(on_veil(whole).boxed())
}

/// What a brand looks like, as its text now reads or last did: its colors
/// with their names on its background, its fonts each set in itself, its
/// styles each with a small picture of what its tool draws in it, and a
/// small diagram drawn in it.
fn specimen(id: WindowId, sheet: &BrandSheet) -> impl WidgetView<App> + use<> {
    // A press on a color, a font or a style selects its lines in the text
    // (the owner's wish, 5 December 2026).
    let pressed = move |place: BrandPlace| {
        move |app: &mut App, _: diagrand_ui_kit::Pressed| {
            app.run(id, Command::Brands(BrandsDo::Show(place)));
        }
    };
    use xilem::masonry::parley::FontFamily;
    let brand = &sheet.shown;
    let inside = SPECIMEN_WIDTH - 2.0 * 8.0 - 14.0;
    let title = |words: &str| label(words.to_owned()).color(colors::DIM);

    // The colors, two to a row, each a square and its name, on the
    // background new canvases are given: a color that would not show
    // against it does not show here either.
    let [red, green, blue] = brand.background.unwrap_or([255, 255, 255]);
    let ground = xilem::Color::from_rgb8(red, green, blue);
    // Words on it in whichever of black and white shows.
    let light = 0.299 * f64::from(red) + 0.587 * f64::from(green) + 0.114 * f64::from(blue);
    let ink = if light > 140.0 {
        xilem::Color::BLACK
    } else {
        xilem::Color::WHITE
    };
    let square = |rgb: [u8; 3], name: String, place: BrandPlace| {
        let [red, green, blue] = rgb;
        press_watch(
            flex_row((
                sized_box(label(""))
                    .fixed_width(Length::const_px(14.0))
                    .fixed_height(Length::const_px(14.0))
                    .background_color(xilem::Color::from_rgb8(red, green, blue))
                    .border(ink.with_alpha(0.35), Length::const_px(1.0)),
                diagrand_ui_kit::elided_label(name, 12.0, ink).flex(1.0),
            ))
            .gap(Length::const_px(6.0)),
            pressed(place),
        )
    };
    let swatch = |at: usize, swatch: &diagrand_engine::brand::Swatch| {
        let name = if swatch.name.is_empty() {
            swatch.hex()
        } else {
            fit_to_show(&swatch.name, 18)
        };
        square(swatch.rgb, name, BrandPlace::Color(at))
    };
    let pairs: Vec<_> = brand
        .colors
        .chunks(2)
        .enumerate()
        .map(|(row, pair)| {
            flex_row((
                swatch(2 * row, &pair[0]).flex(1.0),
                match pair.get(1) {
                    Some(second) => Either::A(swatch(2 * row + 1, second)),
                    None => Either::B(label("")),
                }
                .flex(1.0),
            ))
            .gap(Length::const_px(8.0))
        })
        .collect();
    // The background itself first, where the brand says one: it is what
    // the others are seen against, and has a line of its own in the text.
    let background = brand
        .background
        .map(|rgb| square(rgb, "Background".to_owned(), BrandPlace::Background));
    let colors_box = sized_box(
        flex_col((background, pairs))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(Length::const_px(4.0)),
    )
    .fixed_width(Length::const_px(inside))
    .padding(Length::const_px(8.0))
    .background_color(ground)
    .border(colors::CONTROL_EDGE, Length::const_px(1.0));

    // Each font by its name in the brand and the family this machine
    // draws it in, set in that family; one the machine has not says so,
    // and is in whatever the window's words are in.
    let fonts: Vec<_> = brand
        .fonts
        .iter()
        .enumerate()
        .map(|(at, font)| {
            let (family, here) = font.chosen(&mut crate::choices::is_installed);
            let called = if font.name.is_empty() {
                String::new()
            } else {
                format!("{}: ", fit_to_show(&font.name, 20))
            };
            let size = font
                .size
                .map_or_else(String::new, |size| format!(", {size} pt"));
            let lacking = if here { "" } else { " (not installed)" };
            let words = format!("{called}{}{size}{lacking}", fit_to_show(family, 30));
            let shown = label(words).text_size(15.0);
            press_watch(
                if here {
                    Either::A(shown.font(FontFamily::named(family).into_owned()))
                } else {
                    Either::B(shown.color(colors::DIM))
                },
                pressed(BrandPlace::Font(at)),
            )
        })
        .collect();
    let no_fonts = brand
        .fonts
        .is_empty()
        .then(|| label("It names none.").color(colors::DIM));

    // Each style, with the picture the Apply Style pop-up has of it.
    let styles: Vec<_> = brand
        .styles
        .iter()
        .enumerate()
        .map(|(at, style)| {
            let picture = sheet.pictures.get(at).cloned().flatten();
            let kinds: Vec<&str> = style
                .for_
                .iter()
                .map(|kind| StyleFor::word(*kind))
                .collect();
            let about = if kinds.is_empty() {
                String::new()
            } else {
                format!("for {}", kinds.join(", "))
            };
            press_watch(
                flex_row((
                    match picture {
                        Some(picture) => Either::A(icon(picture, colors::TEXT, "").side(22.0)),
                        None => Either::B(sized_box(label("")).fixed_width(Length::const_px(22.0))),
                    },
                    label(fit_to_show(&style.name, 26)),
                    label(about).color(colors::DIM),
                ))
                .gap(Length::const_px(6.0)),
                pressed(BrandPlace::Style(at)),
            )
        })
        .collect();
    let no_styles = brand
        .styles
        .is_empty()
        .then(|| label("It has none.").color(colors::DIM));

    // A small diagram drawn in it, by the worker, which has the fonts.
    let high = inside * SPECIMEN.1 / SPECIMEN.0;
    let diagram = sized_box(match &sheet.sample {
        Some(picture) => Either::A(image(picture.clone())),
        None => Either::B(label("Drawing…").color(colors::DIM)),
    })
    .fixed_width(Length::const_px(inside))
    .fixed_height(Length::const_px(high))
    .border(colors::CONTROL_EDGE, Length::const_px(1.0));

    let column = sized_box(
        flex_col((
            title("Background and colors"),
            colors_box,
            title("Fonts"),
            flex_col(fonts)
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .gap(Length::const_px(2.0)),
            no_fonts,
            title("Styles"),
            flex_col(styles)
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .gap(Length::const_px(2.0)),
            no_styles,
            title("A diagram in it"),
            diagram,
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(Length::const_px(6.0)),
    )
    .fixed_width(Length::const_px(SPECIMEN_WIDTH - 14.0))
    .padding(Length::const_px(8.0));
    sized_box(portal(column).constrain_horizontal(true))
        .fixed_width(Length::const_px(SPECIMEN_WIDTH))
        .fixed_height(Length::const_px(TALL))
        .background_color(colors::PANEL)
        .border(colors::CONTROL_EDGE, Length::const_px(1.0))
}
