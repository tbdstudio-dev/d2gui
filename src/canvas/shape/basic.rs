use super::ShapeStyle;
use std::fmt;
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BasicShape {
    pub kind: BasicShapeKind,
    pub layout: crate::canvas::LayoutSettings,
    pub icon: Option<String>,
    pub style: ShapeStyle,
}

// Keep the picker and the D2 mapping in sync, retaining unknown imported kinds.
macro_rules! basic_kinds {
    ($($variant:ident => $key:literal),* $(,)?) => {
        #[derive(Clone, Debug, Default, PartialEq)]
        pub enum BasicShapeKind {
            #[default]
            Rectangle,
            $($variant,)*
            Other(String),
        }

        pub const BASIC_KINDS: &[&str] = &["rectangle", $($key),*];

        impl BasicShapeKind {
            pub(super) fn from_d2(key: &str) -> Self {
                match key {
                    "" | "rectangle" => Self::Rectangle,
                    $($key => Self::$variant,)*
                    other => Self::Other(other.into()),
                }
            }

            pub fn as_d2(&self) -> &str {
                match self {
                    Self::Rectangle => "rectangle",
                    $(Self::$variant => $key,)*
                    Self::Other(key) => key,
                }
            }
        }
    };
}

basic_kinds! {
    Square => "square",
    Circle => "circle",
    Oval => "oval",
    Diamond => "diamond",
    Hexagon => "hexagon",
    Cylinder => "cylinder",
    Queue => "queue",
    Package => "package",
    Step => "step",
    Callout => "callout",
    StoredData => "stored_data",
    Person => "person",
    Cloud => "cloud",
    Page => "page",
    Document => "document",
    Image => "image",
}

impl BasicShape {
    pub(super) fn write_d2(
        &self,
        f: &mut fmt::Formatter<'_>,
        id: &str,
        escaped: &str,
        dimensions: super::Dimensions,
        font: &super::LabelFont,
    ) -> fmt::Result {
        let has_custom_kind = self.kind != BasicShapeKind::Rectangle;
        let has_icon = self.icon.as_deref().is_some_and(|s| !s.trim().is_empty());
        let compact = self.style.is_empty()
            && font.size.is_none()
            && font.color.is_none()
            && !has_icon
            && self.layout.explicit().is_none()
            && dimensions == super::Dimensions::default();

        if !has_custom_kind && compact {
            return write!(f, "{}: \"{}\"", id, escaped);
        }

        if compact {
            return write!(
                f,
                "{}: \"{}\" {{ shape: {} }}",
                id,
                escaped,
                self.kind.as_d2()
            );
        }

        writeln!(f, "{}: \"{}\" {{", id, escaped)?;
        for line in self.layout.to_string().lines() {
            writeln!(f, "  {line}")?;
        }
        if has_custom_kind {
            writeln!(f, "  shape: {}", self.kind.as_d2())?;
        }
        dimensions.write_fields(f)?;
        font.write_fields(f)?;
        if let Some(ref icon_url) = self.icon {
            let trimmed = icon_url.trim();
            if !trimmed.is_empty() {
                writeln!(f, "  icon: {:?}", trimmed)?;
            }
        }
        self.style.write_d2_fields(f, "  ")?;
        write!(f, "}}")
    }
}
