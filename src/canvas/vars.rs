use bevy::prelude::*;
use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum D2LayoutEngine {
    #[default]
    Dagre,
    Elk,
}

impl D2LayoutEngine {
    pub fn next(self) -> Self {
        match self {
            Self::Dagre => Self::Elk,
            Self::Elk => Self::Dagre,
        }
    }

    pub fn as_d2(self) -> &'static str {
        match self {
            Self::Dagre => "dagre",
            Self::Elk => "elk",
        }
    }
}

/// 對應 D2 的 `vars: { d2-config: { ... } }` 區塊
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct CanvasVars {
    pub sketch: bool,
    pub theme_id: u32,
    pub layout_engine: D2LayoutEngine,
}

impl Default for CanvasVars {
    fn default() -> Self {
        Self {
            sketch: true,
            theme_id: 200,
            layout_engine: D2LayoutEngine::Dagre,
        }
    }
}

impl fmt::Display for CanvasVars {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "vars: {{\n  d2-config: {{\n    sketch: {}\n    theme-id: {}\n    layout-engine: {}\n  }}\n}}",
            self.sketch,
            self.theme_id,
            self.layout_engine.as_d2(),
        )
    }
}
