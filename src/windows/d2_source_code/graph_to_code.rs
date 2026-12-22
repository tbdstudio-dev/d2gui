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
    let shapes: Vec<_> = all_shapes.iter().collect();
    let mut paths = std::collections::HashMap::new();
    fn emit<'a>(
        shape: &'a CanvasShape,
        prefix: &str,
        shapes: &[&'a CanvasShape],
        paths: &mut std::collections::HashMap<&'a str, String>,
    ) -> String {
        let path = format!("{prefix}{}", shape.id);
        paths.insert(&shape.id, path.clone());
        let mut text = shape.to_string();
        let mut children = shapes
            .iter()
            .filter(|s| s.parent_id.as_ref() == Some(&shape.id))
            .peekable();
        if children.peek().is_some() {
            if text.ends_with('}') {
                text.pop();
            } else {
                text.push_str(" {");
            }
            for child in children {
                let nested = emit(child, &format!("{path}."), shapes, paths);
                for line in nested.lines() {
                    text.push_str("\n  ");
                    text.push_str(line);
                }
            }
            text.push_str("\n}");
        }
        text
    }
    for shape in shapes.iter().filter(|s| s.parent_id.is_none()) {
        lines.push(emit(shape, "", &shapes, &mut paths));
    }
    for arrow in all_arrows {
        let mut qualified = arrow.clone();
        for node in &mut qualified.nodes {
            if let Some(path) = paths.get(node.shape_id.as_str()) {
                node.shape_id = path.clone();
            }
        }
        let s = qualified.to_string();
        if !s.is_empty() {
            lines.push(s);
        }
    }

    lines.join("\n")
}
