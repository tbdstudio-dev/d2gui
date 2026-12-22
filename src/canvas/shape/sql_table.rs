use super::scalar;
use std::fmt;
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SqlTable {
    pub columns: Vec<SqlColumn>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SqlColumn {
    pub name: String,
    pub ty: String,
    pub constraint: Option<String>,
}

impl fmt::Display for SqlColumn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", scalar(&self.name), scalar(&self.ty))?;
        if let Some(constraint) = &self.constraint {
            write!(f, " {{constraint: {}}}", constraint)?;
        }
        Ok(())
    }
}

impl SqlColumn {
    pub fn summary(&self) -> String {
        let constraint = match self.constraint.as_deref().unwrap_or_default() {
            "primary-key" => "PK ",
            "foreign-key" => "FK ",
            "unique" => "UQ ",
            _ => "",
        };
        format!("{constraint}{}: {}", self.name, self.ty)
    }
}
