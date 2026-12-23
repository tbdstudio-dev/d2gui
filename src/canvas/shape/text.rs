use std::fmt;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum TextFormat {
    #[default]
    Plain,
    Block(String),
}

impl TextFormat {
    pub const LANGUAGES: &[(&str, &str)] = &[
        ("md", "Markdown"),
        ("rust", "Rust"),
        ("javascript", "JavaScript"),
        ("python", "Python"),
        ("go", "Go"),
        ("sql", "SQL"),
        ("latex", "LaTeX"),
    ];
    pub fn label(&self) -> &str {
        match self {
            Self::Plain => "Plain text",
            Self::Block(tag) => Self::language_name(tag),
        }
    }
    pub fn language_name(tag: &str) -> &str {
        let key = match tag {
            "markdown" => "md",
            "tex" => "latex",
            "js" => "javascript",
            "py" => "python",
            tag => tag,
        };
        Self::LANGUAGES
            .iter()
            .find(|(k, _)| *k == key)
            .map_or(tag, |(_, name)| name)
    }
}

// CanvasShape::label holds the full multiline content in both formats.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextShape {
    pub format: TextFormat,
    pub near: Option<String>,
    pub style: TextStyle,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextStyle {
    pub font_size: Option<u8>,
    pub font_color: Option<String>,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    pub extra: std::collections::BTreeMap<String, String>,
}

impl TextStyle {
    fn fields(&self) -> Vec<String> {
        let mut fields = Vec::new();
        if let Some(size) = self.font_size {
            fields.push(format!("style.font-size: {size}"));
        }
        if let Some(color) = &self.font_color {
            fields.push(format!("style.font-color: {color:?}"));
        }
        for (key, value) in [
            ("bold", self.bold),
            ("italic", self.italic),
            ("underline", self.underline),
        ] {
            if let Some(v) = value {
                fields.push(format!("style.{key}: {v}"));
            }
        }
        for (key, value) in &self.extra {
            fields.push(format!("style.{key}: {value}"));
        }
        fields
    }
}

impl TextShape {
    pub(super) fn write_d2(
        &self,
        f: &mut fmt::Formatter<'_>,
        id: &str,
        content: &str,
        dimensions: super::Dimensions,
    ) -> fmt::Result {
        let mut fields = self.style.fields();
        fields.extend(dimensions.fields());
        if let Some(pos) = &self.near {
            fields.insert(0, format!("near: {pos}"));
        }
        match &self.format {
            TextFormat::Plain => {
                let quoted = serde_json::to_string(content).expect("string serialization");
                write!(f, "{id}: {quoted}")?;
                fields.insert(0, "shape: text".into());
            }
            TextFormat::Block(language) => {
                // D2 ends block strings at the first matching run of pipes.
                let longest = content.split(|c| c != '|').map(str::len).max().unwrap_or(0);
                let fence = "|".repeat(longest + 1);
                writeln!(f, "{id}: {fence}{language}")?;
                for line in content.split('\n') {
                    writeln!(f, "  {line}")?;
                }
                write!(f, "{fence}")?;
            }
        }
        if !fields.is_empty() {
            write!(f, " {{{}}}", fields.join("; "))?;
        }
        Ok(())
    }
}
