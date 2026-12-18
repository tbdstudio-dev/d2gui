use bevy::prelude::*;
use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum D2LayoutEngine {
    #[default]
    Dagre,
    Elk,
}

impl D2LayoutEngine {
    pub fn as_d2(self) -> &'static str {
        match self {
            Self::Dagre => "dagre",
            Self::Elk => "elk",
        }
    }
}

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
        if self.d2_config.is_empty() && self.vars.is_empty() {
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
