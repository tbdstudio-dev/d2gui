use crate::canvas::{CanvasArrow, CanvasShape, CanvasVars, LayoutSettings};

pub fn build_d2_source_string<'a>(
    all_layouts: impl Iterator<Item = &'a LayoutSettings>,
    all_vars: impl Iterator<Item = &'a CanvasVars>,
    all_shapes: impl Iterator<Item = &'a CanvasShape>,
    all_arrows: impl Iterator<Item = &'a CanvasArrow>,
) -> String {
    let mut lines: Vec<String> = Vec::new();

    let all_layouts: Vec<_> = all_layouts.collect();
    let sequence = all_layouts.iter().any(|s| s.sequence());
    for settings in all_layouts {
        lines.push(settings.to_string());
    }
    for vars in all_vars {
        lines.push(vars.to_string());
    }
    let shapes: Vec<_> = all_shapes.collect();
    let mut paths = std::collections::HashMap::new();
    fn emit<'a>(
        shape: &'a CanvasShape,
        prefix: &str,
        in_sequence: bool,
        shapes: &[&'a CanvasShape],
        paths: &mut std::collections::HashMap<&'a str, String>,
    ) -> String {
        let path = format!("{prefix}{}", shape.id);
        paths.insert(&shape.id, path.clone());
        // Sequence diagrams own their entire subtree. Keep inactive settings
        // in memory so changing the layout back restores them.
        let mut sequence = in_sequence;
        let mut text = match &shape.kind {
            crate::canvas::shape::ShapeKind::Basic(b)
                if in_sequence && b.layout.explicit().is_some() =>
            {
                let mut copy = shape.clone();
                if let crate::canvas::shape::ShapeKind::Basic(b) = &mut copy.kind {
                    b.layout = Default::default();
                }
                copy.to_string()
            }
            crate::canvas::shape::ShapeKind::Basic(b) => {
                sequence |= b.layout.sequence();
                shape.to_string()
            }
            _ => shape.to_string(),
        };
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
                let nested = emit(child, &format!("{path}."), sequence, shapes, paths);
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
        lines.push(emit(shape, "", sequence, &shapes, &mut paths));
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
