//! Things found wrong with a document while reading it.
//!
//! None of these stop a document from loading. They are reported so that a
//! person, or `diagrand check`, can see what was tolerated.

use std::fmt;

/// What kind of problem an [`Issue`] is. Each has a stable name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IssueKind {
    /// The document was written by a newer schema than Diagrand knows.
    NewerVersion,
    /// A graphic has a `Class` Diagrand does not know, or none.
    UnknownClass,
    /// A list that should hold dictionaries holds something else.
    MalformedList,
    /// Groups nest deeper than Diagrand reads.
    NestingTooDeep,
    /// A graphic names a layer its canvas does not have.
    LayerOutOfRange,
    /// Two graphics on one canvas share an ID.
    DuplicateId,
    /// A connection or a label refers to a graphic that is not there.
    DanglingReference,
    /// A shape uses an image the document does not list.
    MissingImage,
}

impl IssueKind {
    /// The name used in listings and to switch a check off.
    pub fn name(self) -> &'static str {
        match self {
            Self::NewerVersion => "newer-version",
            Self::UnknownClass => "unknown-class",
            Self::MalformedList => "malformed-list",
            Self::NestingTooDeep => "nesting-too-deep",
            Self::LayerOutOfRange => "layer-out-of-range",
            Self::DuplicateId => "duplicate-id",
            Self::DanglingReference => "dangling-reference",
            Self::MissingImage => "missing-image",
        }
    }
}

/// One problem found in a document.
#[derive(Debug, Clone, PartialEq)]
pub struct Issue {
    pub kind: IssueKind,
    /// The position of the canvas concerned, counting from 1.
    pub canvas: Option<usize>,
    /// The ID of the graphic concerned.
    pub graphic: Option<i64>,
    pub message: String,
}

impl Issue {
    pub(crate) fn document(kind: IssueKind, message: String) -> Self {
        Self {
            kind,
            canvas: None,
            graphic: None,
            message,
        }
    }

    pub(crate) fn graphic(kind: IssueKind, graphic: i64, message: String) -> Self {
        Self {
            kind,
            canvas: None,
            graphic: Some(graphic),
            message,
        }
    }
}

impl fmt::Display for Issue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.kind.name())?;
        if let Some(canvas) = self.canvas {
            write!(f, "  canvas {canvas}")?;
        }
        if let Some(graphic) = self.graphic {
            write!(f, "  #{graphic}")?;
        }
        write!(f, "  {}", self.message)
    }
}
