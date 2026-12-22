use bevy::prelude::*;
use std::fmt;

macro_rules! choices {
    ($name:ident, $($variant:ident => $key:literal),+) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum $name { $($variant),+ }
        impl $name {
            pub const ALL: &[Self] = &[$(Self::$variant),+];
            pub fn as_d2(self) -> &'static str {
                match self { $(Self::$variant => $key),+ }
            }
            pub fn parse(value: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|v| v.as_d2().eq_ignore_ascii_case(value))
            }
        }
    };
}
choices!(D2Layout, Auto=>"auto", Orthogonal=>"orthogonal", Hierarchical=>"hierarchical", Sequence=>"sequence", Grid=>"grid", Cycle=>"cycle");
choices!(D2Direction, Down=>"down", Right=>"right", Up=>"up", Left=>"left");

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct LayoutSettings {
    pub layout: Option<D2Layout>,
    pub direction: Option<D2Direction>,
}

impl LayoutSettings {
    pub fn sequence(self) -> bool {
        self.layout == Some(D2Layout::Sequence)
    }

    pub fn explicit(self) -> Option<Self> {
        (self != Self::default()).then_some(self)
    }
}

impl fmt::Display for LayoutSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(layout) = self.layout {
            write!(f, "layout: {}", layout.as_d2())?;
            if self.sequence() && self.direction != Some(D2Direction::Down) {
                return Ok(());
            }
            if self.direction.is_some() {
                writeln!(f)?;
            }
        }
        if let Some(direction) = self.direction {
            write!(f, "direction: {}", direction.as_d2())?;
        }
        Ok(())
    }
}
