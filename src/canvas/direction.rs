use bevy::prelude::*;
use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum D2Direction {
    #[default]
    Down,
    Right,
    Up,
    Left,
}

impl D2Direction {
    pub fn next(self) -> Self {
        match self {
            Self::Down => Self::Right,
            Self::Right => Self::Up,
            Self::Up => Self::Left,
            Self::Left => Self::Down,
        }
    }

    pub fn as_d2(self) -> &'static str {
        match self {
            Self::Down => "down",
            Self::Right => "right",
            Self::Up => "up",
            Self::Left => "left",
        }
    }
}

/// 對應 D2 的 `direction: down` 區塊
#[derive(Component, Clone, Debug, PartialEq, Eq, Default)]
pub struct CanvasDirection {
    pub direction: D2Direction,
}

impl fmt::Display for CanvasDirection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "direction: {}", self.direction.as_d2())
    }
}
