use bevy::prelude::*;
use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum D2LayoutEngine {
    #[default]
    Dagre,
    Elk,
    Tala,
}

impl D2LayoutEngine {
    pub fn as_d2(self) -> &'static str {
        match self {
            Self::Dagre => "dagre",
            Self::Elk => "elk",
            Self::Tala => "tala",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct D2Theme {
    pub id: u32,
    pub label: &'static str,
}

pub const D2_THEMES: [D2Theme; 20] = [
    D2Theme {
        id: 0,
        label: "0 (Neutral Default)",
    },
    D2Theme {
        id: 1,
        label: "1 (Neutral Grey)",
    },
    D2Theme {
        id: 3,
        label: "3 (Flagship Terrastruct)",
    },
    D2Theme {
        id: 4,
        label: "4 (Cool Classics)",
    },
    D2Theme {
        id: 5,
        label: "5 (Mixed Berry Blue)",
    },
    D2Theme {
        id: 6,
        label: "6 (Grape Soda)",
    },
    D2Theme {
        id: 7,
        label: "7 (Aubergine)",
    },
    D2Theme {
        id: 8,
        label: "8 (Colorblind Clear)",
    },
    D2Theme {
        id: 100,
        label: "100 (Vanilla Nitro Cola)",
    },
    D2Theme {
        id: 101,
        label: "101 (Orange Creamsicle)",
    },
    D2Theme {
        id: 102,
        label: "102 (Shirley Temple)",
    },
    D2Theme {
        id: 103,
        label: "103 (Earth Tones)",
    },
    D2Theme {
        id: 104,
        label: "104 (Everglade Green)",
    },
    D2Theme {
        id: 105,
        label: "105 (Buttered Toast)",
    },
    D2Theme {
        id: 200,
        label: "200 (Dark Mauve)",
    },
    D2Theme {
        id: 201,
        label: "201 (Dark Flagship Terrastruct)",
    },
    D2Theme {
        id: 300,
        label: "300 (Terminal)",
    },
    D2Theme {
        id: 301,
        label: "301 (Terminal Grayscale)",
    },
    D2Theme {
        id: 302,
        label: "302 (Origami)",
    },
    D2Theme {
        id: 303,
        label: "303 (C4)",
    },
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct D2Var {
    pub key: String,
    pub value: String,
}

impl D2Var {
    pub fn new(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
        }
    }
}

/// 對應 D2 的 `vars: { d2-config: { ... } ... }` 區塊（預設為空，只保留非預設設定）
#[derive(Component, Clone, Debug, PartialEq, Eq, Default)]
pub struct CanvasVars {
    pub d2_config: Vec<D2Var>,
    pub vars: Vec<D2Var>,
}

impl CanvasVars {
    pub fn is_empty(&self) -> bool {
        self.d2_config.is_empty() && self.vars.is_empty()
    }

    pub fn get_d2_config(&self, key: &str) -> Option<&str> {
        self.d2_config
            .iter()
            .find(|v| v.key == key)
            .map(|v| v.value.as_str())
    }

    pub fn set_d2_config(&mut self, key: impl Into<String>, value: impl Into<String>) {
        let key = key.into();
        let value = value.into();
        if let Some(existing) = self.d2_config.iter_mut().find(|v| v.key == key) {
            existing.value = value;
        } else {
            self.d2_config.push(D2Var::new(key, value));
        }
    }

    /// 移除 `d2-config` 中的指定 key（恢復預設值時使用）
    pub fn remove_d2_config(&mut self, key: &str) {
        self.d2_config.retain(|v| v.key != key);
    }

    pub fn set_var(&mut self, key: impl Into<String>, value: impl Into<String>) {
        let key = key.into();
        let value = value.into();
        if let Some(existing) = self.vars.iter_mut().find(|v| v.key == key) {
            existing.value = value;
        } else {
            self.vars.push(D2Var::new(key, value));
        }
    }
}

impl fmt::Display for CanvasVars {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_empty() {
            return Ok(());
        }

        writeln!(f, "vars: {{")?;

        if !self.d2_config.is_empty() {
            writeln!(f, "  d2-config: {{")?;
            for item in &self.d2_config {
                writeln!(f, "    {}: {}", item.key, item.value)?;
            }
            writeln!(f, "  }}")?;
        }

        for item in &self.vars {
            writeln!(f, "  {}: {}", item.key, item.value)?;
        }

        write!(f, "}}")
    }
}

pub(crate) const HAND_LIMIT: usize = 24;

#[derive(Clone)]
pub enum VariableEdit {
    Add(D2Var),
    Replace(String, D2Var),
    Remove(String),
}

impl VariableEdit {
    pub(crate) fn updated(
        &self,
        current: &CanvasVars,
        source: &str,
    ) -> Result<CanvasVars, &'static str> {
        let mut next = current.clone();
        let old = match self {
            Self::Add(_) => None,
            Self::Replace(key, _) | Self::Remove(key) => Some(key),
        };
        let item = match self {
            Self::Add(v) | Self::Replace(_, v) => Some(v),
            Self::Remove(_) => None,
        };
        if let Some(v) = item {
            if v.key.is_empty()
                || v.key == "d2-config"
                || v.key.starts_with(|c: char| c.is_ascii_digit())
                || !v
                    .key
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            {
                return Err("Use a name like server_name");
            }
            if old != Some(&v.key) && current.vars.iter().any(|x| x.key == v.key) {
                return Err("Name already exists");
            }
            if v.value.trim().is_empty() || v.value.contains(['\n', '\r']) {
                return Err("Enter a single-line value");
            }
        }
        if let Some(key) = old {
            if item.is_none_or(|v| v.key != *key) && source.contains(&format!("${{{key}}}")) {
                return Err("In use: remove references first");
            }
            let i = next
                .vars
                .iter()
                .position(|x| x.key == *key)
                .ok_or("Variable no longer exists")?;
            if let Some(v) = item {
                next.vars[i] = v.clone();
            } else {
                next.vars.remove(i);
            }
        } else if let Some(v) = item {
            if next.vars.len() >= HAND_LIMIT {
                return Err("24 card limit");
            }
            next.vars.push(v.clone());
        }
        if !next.is_empty() && super::import::source_vars(&next.to_string()).as_ref() != Some(&next)
        {
            return Err("Check value or add double quotes");
        }
        Ok(next)
    }
}

#[test]
fn hand_limit_allows_replacement_and_reuse() {
    use VariableEdit::*;
    let mut vars = CanvasVars::default();
    vars.set_d2_config("theme-id", "3");
    for i in 0..HAND_LIMIT {
        vars = Add(D2Var::new(format!("v{i}"), "1"))
            .updated(&vars, "")
            .unwrap();
    }
    let extra = Add(D2Var::new("extra", "2"));
    assert!(extra.updated(&vars, "").is_err());
    vars = Replace("v0".into(), D2Var::new("v0", "3"))
        .updated(&vars, "${v0}")
        .unwrap();
    vars = Remove("v1".into()).updated(&vars, "${v11}").unwrap();
    vars = extra.updated(&vars, "").unwrap();
    assert_eq!(vars.vars.len(), HAND_LIMIT);
    assert_eq!(vars.get_d2_config("theme-id"), Some("3"));
}
