use std::fmt;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Member {
    pub name: String,
    pub ty: String,
    pub constraint: String,
}

pub fn structured_kind(kind: &str) -> Option<&'static str> {
    match kind {
        "class" => Some("UML Class"),
        "sql-table" | "sql_table" => Some("SQL Table"),
        _ => None,
    }
}

// Keep simple D2 identifiers and signatures readable. Quote array types,
// qualified names and punctuation that D2 would interpret as syntax.
fn scalar(value: &str) -> String {
    if !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_alphanumeric() || "_ (),+".contains(c))
    {
        value.to_owned()
    } else {
        serde_json::to_string(value).expect("string serialization")
    }
}

impl fmt::Display for Member {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", scalar(&self.name), scalar(&self.ty))?;
        if !self.constraint.is_empty() {
            write!(f, " {{constraint: {}}}", self.constraint)?;
        }
        Ok(())
    }
}

impl Member {
    pub fn summary(&self) -> String {
        let constraint = match self.constraint.as_str() {
            "primary-key" => "PK ",
            "foreign-key" => "FK ",
            "unique" => "UQ ",
            _ => "",
        };
        format!("{constraint}{}: {}", self.name, self.ty)
    }
}
