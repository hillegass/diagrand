//! A light look for the toolkit's widgets: dark text on white and pale
//! grey, with small, close-set controls, as a drawing program on a desktop
//! has them.
//!
//! Masonry's own theme is dark and roomy. This is its table of defaults
//! ([`properties`]) with the colors turned round and the padding taken
//! in, and the handful of colors an application needs to paint the parts
//! that are its own in keeping ([`colors`]). Nothing here is any other
//! program's artwork: it is a set of greys and one blue.

use xilem::Color;
use xilem::masonry::core::{DefaultProperties, PropertySet, PropertyStack, Selector};
use xilem::masonry::layout::{AsUnit, Length};
use xilem::masonry::properties::{
    Background, BorderColor, BorderWidth, CaretColor, CheckmarkColor, ContentColor, CornerRadius,
    Gap, Padding, PlaceholderColor, SelectionColor,
};
use xilem::masonry::widgets::{Button, Checkbox, Flex, Label, TextArea, TextInput};

/// The colors of the light look.
pub mod colors {
    use xilem::Color;

    /// Behind the toolbar: the lightest part of the window.
    pub const BAR: Color = Color::from_rgb8(0xFF, 0xFF, 0xFF);
    /// Behind the panels at the sides and the bar along the bottom.
    pub const PANEL: Color = Color::from_rgb8(0xF6, 0xF6, 0xF6);
    /// The desk the page lies on.
    pub const DESK: Color = Color::from_rgb8(0xBF, 0xBF, 0xBF);
    /// The lines between the parts of the window, and round a control.
    pub const EDGE: Color = Color::from_rgb8(0xDE, 0xDE, 0xDE);
    /// The edge of a control, a little darker than between parts.
    pub const CONTROL_EDGE: Color = Color::from_rgb8(0xC6, 0xC6, 0xC6);
    /// Text.
    pub const TEXT: Color = Color::from_rgb8(0x26, 0x26, 0x26);
    /// Text that matters less, or cannot be used now.
    pub const DIM: Color = Color::from_rgb8(0x8A, 0x8A, 0x8A);
    /// Behind what went wrong, in its band over the bar along the bottom.
    pub const MESSAGE: Color = Color::from_rgb8(0xFF, 0xF4, 0xCE);
    /// Behind a control: a button, a field.
    pub const CONTROL: Color = Color::from_rgb8(0xFF, 0xFF, 0xFF);
    /// Behind a control while it is pressed.
    pub const PRESSED: Color = Color::from_rgb8(0xE2, 0xE2, 0xE2);
    /// Behind what is chosen of several: a row of a list.
    pub const CHOSEN: Color = Color::from_rgb8(0xDC, 0xDD, 0xDC);
    /// Behind the one of several buttons that is in force, with
    /// [`ON_STRONG`] on it: the tool in hand.
    pub const STRONG: Color = Color::from_rgb8(0x7F, 0x7F, 0x7F);
    pub const ON_STRONG: Color = Color::from_rgb8(0xFF, 0xFF, 0xFF);
    /// What marks the focus, a selection, a thing switched on.
    pub const ACCENT: Color = Color::from_rgb8(0x3D, 0x86, 0xF7);
    /// The smart guides, which show what a thing being moved is lined up
    /// with: the selection's blue made a little lighter, so that they
    /// show on a dark canvas as well as on a light one (the owner's wish,
    /// 5 December 2026).
    pub const SMART_GUIDE: Color = Color::from_rgb8(0x5C, 0x9D, 0xFF);
    /// The ruler guides across a canvas: a hue of their own, so that they
    /// are not taken for what is selected.
    pub const GUIDE: Color = Color::from_rgb8(0xD9, 0x3E, 0xC4);
    /// Magnets, where lines attach: pink, as OmniGraffle shows them.
    pub const MAGNET: Color = Color::from_rgb8(0xF0, 0x5A, 0x8C);
}

/// The table of defaults for the light look, to give a window in place of
/// the toolkit's own.
pub fn properties() -> DefaultProperties {
    use colors::*;

    let mut properties = xilem::masonry::theme::default_property_set();
    let edge = BorderColor {
        color: CONTROL_EDGE,
    };

    // Button: white, a thin grey edge, small.
    properties.insert::<Button, _>(Padding::from_vh(3.px(), 9.px()));
    properties.insert::<Button, _>(CornerRadius { radius: 5.px() });
    properties.insert::<Button, _>(Background::Color(CONTROL));
    properties.insert::<Button, _>(edge);
    {
        let mut stack = PropertyStack::new();
        stack.push_layer(
            Selector::new().with_hovered(true),
            BorderColor { color: DIM },
        );
        stack.push_layer(
            Selector::new().with_focused(true),
            BorderColor { color: ACCENT },
        );
        stack.push_layer(
            Selector::new().with_active(true),
            Background::Color(PRESSED),
        );
        stack.push_layer(
            Selector::new().with_disabled(true),
            Background::Color(PANEL),
        );
        properties.insert_stack::<Button>(stack);
    }

    // Checkbox.
    properties.insert::<Checkbox, _>(Background::Color(CONTROL));
    properties.insert::<Checkbox, _>(edge);
    properties.insert::<Checkbox, _>(CheckmarkColor { color: TEXT });
    {
        let mut stack = PropertyStack::new();
        stack.push_layer(
            Selector::new().with_hovered(true),
            BorderColor { color: DIM },
        );
        stack.push_layer(
            Selector::new().with_focused(true),
            BorderColor { color: ACCENT },
        );
        stack.push_layer(
            Selector::new().with_active(true),
            Background::Color(PRESSED),
        );
        stack.push_layer(
            Selector::new().with_disabled(true),
            PropertySet::new()
                .with(Background::Color(PANEL))
                .with(CheckmarkColor { color: DIM }),
        );
        properties.insert_stack::<Checkbox>(stack);
    }

    // A field to type in.
    properties.insert::<TextInput, _>(Padding::from_vh(3.px(), 6.px()));
    properties.insert::<TextInput, _>(CornerRadius { radius: 4.px() });
    properties.insert::<TextInput, _>(BorderWidth {
        width: Length::const_px(1.0),
    });
    properties.insert::<TextInput, _>(edge);
    properties.insert::<TextInput, _>(PlaceholderColor::new(DIM));
    properties.insert::<TextInput, _>(CaretColor { color: TEXT });
    properties.insert::<TextInput, _>(SelectionColor { color: ACCENT });
    properties.insert::<TextInput, _>(Background::Color(CONTROL));
    {
        let mut stack = PropertyStack::new();
        stack.push_layer(
            Selector::classes(&["#unfocused"]),
            SelectionColor { color: CHOSEN },
        );
        stack.push_layer(
            Selector::new().with_focused(true),
            BorderColor { color: ACCENT },
        );
        stack.push_layer(
            Selector::new().with_disabled(true),
            Background::Color(PANEL),
        );
        properties.insert_stack::<TextInput>(stack);
    }
    light_text::<false>(&mut properties);
    light_text::<true>(&mut properties);

    // Words.
    properties.insert::<Label, _>(ContentColor::new(TEXT));
    {
        let mut stack = PropertyStack::new();
        stack.push_layer(Selector::new().with_disabled(true), ContentColor::new(DIM));
        properties.insert_stack::<Label>(stack);
    }

    // Things in a row or a column stand closer than the toolkit has them.
    properties.insert::<Flex, _>(Gap::new(Length::const_px(6.0)));
    properties
}

/// Dark text, a dark caret and a blue selection for text that is typed.
fn light_text<const EDITABLE: bool>(properties: &mut DefaultProperties) {
    use colors::*;

    properties.insert::<TextArea<EDITABLE>, _>(ContentColor::new(TEXT));
    properties.insert::<TextArea<EDITABLE>, _>(CaretColor { color: TEXT });
    properties.insert::<TextArea<EDITABLE>, _>(SelectionColor { color: ACCENT });
    let mut stack = PropertyStack::new();
    stack.push_layer(Selector::new().with_disabled(true), ContentColor::new(DIM));
    properties.insert_stack::<TextArea<EDITABLE>>(stack);
}

/// The color a window is cleared to before anything is drawn in it.
pub const WINDOW: Color = colors::PANEL;
