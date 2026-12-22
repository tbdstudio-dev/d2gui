use bevy::prelude::*;

use crate::canvas::{CanvasArrow, CanvasDirection, CanvasShape, CanvasVars};

pub fn build_d2_source_string(
    all_dirs: &Query<&CanvasDirection>,
    all_vars: &Query<&CanvasVars>,
    all_shapes: &Query<&CanvasShape>,
    all_arrows: &Query<&CanvasArrow>,
) -> String {
    let mut lines: Vec<String> = Vec::new();

    for dir in all_dirs {
        lines.push(dir.to_string());
    }
    for vars in all_vars {
        lines.push(vars.to_string());
    }
    for shape in all_shapes {
        lines.push(shape.to_string());
    }
    for arrow in all_arrows {
        let s = arrow.to_string();
        if !s.is_empty() {
            lines.push(s);
        }
    }

    lines.join("\n")
}
