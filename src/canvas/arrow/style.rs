use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ArrowDirection {
    #[default]
    Forward, // ->
    Backward,      // <-
    Bidirectional, // <->
    Line,          // --
}

impl ArrowDirection {
    pub const ALL: [Self; 4] = [
        Self::Line,
        Self::Forward,
        Self::Backward,
        Self::Bidirectional,
    ];

    pub fn as_d2_str(self) -> &'static str {
        match self {
            Self::Forward => "->",
            Self::Backward => "<-",
            Self::Bidirectional => "<->",
            Self::Line => "--",
        }
    }

    pub fn from_d2_str(s: &str) -> Self {
        match s.trim() {
            "<-" => Self::Backward,
            "<->" => Self::Bidirectional,
            "--" => Self::Line,
            _ => Self::Forward,
        }
    }

    pub fn has_start_head(self) -> bool {
        matches!(self, Self::Backward | Self::Bidirectional)
    }

    pub fn has_end_head(self) -> bool {
        matches!(self, Self::Forward | Self::Bidirectional)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ArrowStyle {
    pub stroke: Option<String>,
    pub stroke_width: Option<u8>,
    pub animated: bool,
}

impl ArrowStyle {
    pub fn is_empty(&self) -> bool {
        self.stroke.is_none() && self.stroke_width.is_none() && !self.animated
    }

    pub fn write_d2_fields(&self, f: &mut fmt::Formatter<'_>, indent: &str) -> fmt::Result {
        if let Some(ref stroke) = self.stroke {
            writeln!(f, "{indent}style.stroke: {stroke:?}")?;
        }
        if let Some(w) = self.stroke_width {
            writeln!(f, "{indent}style.stroke-width: {w}")?;
        }
        if self.animated {
            writeln!(f, "{indent}style.animated: true")?;
        }
        Ok(())
    }
}
