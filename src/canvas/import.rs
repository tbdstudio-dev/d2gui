use super::{
    ArrowNode, CanvasShape,
    arrow::{ArrowDirection, ArrowHeadAssets, ArrowStyle, CanvasArrow, spawn_styled_arrow},
    document::ArrowData,
    shape::{ClassMember, ShapeKind, SqlColumn},
    spawn_draggable_shape,
};
use bevy::prelude::*;

#[derive(Default)]
pub(crate) struct ParsedGraph {
    shapes: Vec<CanvasShape>,
    arrows: Vec<ArrowData>,
}

// Split at one nesting level, keeping quoted types and constraint blocks intact.
fn statements(text: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut current = String::new();
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    let mut comment = false;
    for ch in text.chars().chain(['\n']) {
        if comment {
            if ch != '\n' {
                continue;
            }
            comment = false;
        }
        if escaped {
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
        } else {
            match ch {
                '"' | '\'' => quote = Some(ch),
                '#' if current
                    .rsplit(['\n', ';'])
                    .next()
                    .unwrap_or_default()
                    .trim()
                    .is_empty() =>
                {
                    comment = true;
                    continue;
                }
                '{' => depth += 1,
                '}' => depth = depth.saturating_sub(1),
                '\n' | ';' if depth == 0 => {
                    if !current.trim().is_empty() {
                        result.push(current.trim().to_owned());
                    }
                    current.clear();
                    continue;
                }
                _ => {}
            }
        }
        current.push(ch);
    }
    result
}

fn value(raw: &str) -> String {
    let raw = raw.trim();
    serde_json::from_str::<String>(raw).unwrap_or_else(|_| raw.to_owned())
}

fn block(rhs: &str) -> (&str, &str) {
    if let Some(inner) = rhs.trim_end().strip_suffix('}')
        && let Some((label, body)) = inner.split_once('{')
    {
        (label.trim(), body)
    } else {
        (rhs.trim(), "")
    }
}

fn parse_shape(id: &str, rhs: &str) -> CanvasShape {
    let (label, body) = block(rhs);
    let properties = statements(body);
    let entries: Vec<_> = properties
        .iter()
        .filter_map(|line| line.split_once(':'))
        .map(|(k, v)| (k.trim(), v.trim()))
        .collect();
    let kind = entries
        .iter()
        .find(|(k, _)| *k == "shape")
        .map(|(_, v)| value(v))
        .unwrap_or_else(|| "rectangle".into());
    let mut shape = CanvasShape::new(
        id.into(),
        if label.is_empty() {
            id.into()
        } else {
            value(label)
        },
        ShapeKind::from_d2(&kind),
    );
    if let ShapeKind::Basic(b) = &mut shape.kind {
        for (key, v) in entries {
            let v = value(v);
            match key {
                "icon" => b.icon = Some(v),
                "style.fill" => b.style.fill = Some(v),
                "style.stroke" => b.style.stroke = Some(v),
                "style.stroke-width" => b.style.stroke_width = v.parse().ok(),
                "style.stroke-dash" => b.style.stroke_dash = v.parse().ok(),
                "style.border-radius" => b.style.border_radius = v.parse().ok(),
                "style.shadow" => b.style.shadow = v == "true",
                "style.3d" => b.style.three_d = v == "true",
                _ => {}
            }
        }
    } else {
        for (key, rhs) in entries {
            if key == "shape" || key.starts_with("style.") || key == "icon" {
                continue;
            }
            let (ty, attrs) = block(rhs);
            match &mut shape.kind {
                ShapeKind::Class(c) => c.members.push(ClassMember::from_d2(value(key), value(ty))),
                ShapeKind::SqlTable(t) => {
                    let constraint = statements(attrs)
                        .iter()
                        .find_map(|line| {
                            let (key, val) = line.split_once(':')?;
                            (key.trim() == "constraint").then(|| value(val))
                        })
                        .filter(|s| !s.is_empty());
                    t.columns.push(SqlColumn {
                        name: value(key),
                        ty: value(ty),
                        constraint,
                    });
                }
                ShapeKind::Basic(_) => {}
            }
        }
    }
    shape
}

// Resolve source paths separately from the stable, globally unique canvas IDs.
#[derive(Default)]
struct Parser {
    graph: ParsedGraph,
    paths: std::collections::HashMap<String, usize>,
}
impl Parser {
    fn ensure(&mut self, path: &str) -> Option<usize> {
        if let Some(&i) = self.paths.get(path) {
            return Some(i);
        }
        let (parent, name) = match path.rsplit_once('.') {
            Some((prefix, name)) => {
                let i = self.ensure(prefix)?;
                let s = &self.graph.shapes[i];
                if !matches!(s.kind, ShapeKind::Basic(_)) {
                    return None;
                }
                (Some(s.id.clone()), name)
            }
            None => (None, path),
        };
        if name.is_empty() {
            return None;
        }
        let mut id = name.to_string();
        let mut suffix = 2;
        while self.graph.shapes.iter().any(|s| s.id == id) {
            id = format!("{name}_{suffix}");
            suffix += 1;
        }
        let mut shape = CanvasShape::new(id, name.into(), default());
        shape.parent_id = parent;
        let i = self.graph.shapes.len();
        self.graph.shapes.push(shape);
        self.paths.insert(path.into(), i);
        Some(i)
    }
    fn scope(&mut self, scope: &str, body: &str) -> Option<()> {
        for line in statements(body) {
            // Colons inside the style block of an unlabelled edge are not labels.
            let (start, _) = block(&line);
            let (head, rhs) = if start.contains(':') {
                line.split_once(':')?
            } else {
                (line.as_str(), "")
            };
            let head = head.trim();
            if matches!(
                head,
                "" | "direction"
                    | "vars"
                    | "shape"
                    | "icon"
                    | "label"
                    | "style"
                    | "tooltip"
                    | "link"
                    | "width"
                    | "height"
            ) || head.starts_with("style.")
            {
                continue;
            }
            if let Some(sep) = ["<->", "->", "<-", "--"]
                .into_iter()
                .find(|sep| head.contains(sep))
            {
                let mut shape_ids = Vec::new();
                for part in block(head).0.split(sep) {
                    let mut base = scope;
                    let mut key = part.trim();
                    while let Some(rest) = key.strip_prefix("_.") {
                        base = base.rsplit_once('.').map_or("", |(p, _)| p);
                        key = rest;
                    }
                    let path = if base.is_empty() {
                        key.to_owned()
                    } else {
                        format!("{base}.{key}")
                    };
                    let i = self.ensure(&path)?;
                    shape_ids.push(self.graph.shapes[i].id.clone());
                }
                let (label, attrs) = block(rhs);
                let label = value(label);
                let mut style = ArrowStyle::default();
                for attr in statements(if rhs.is_empty() { block(head).1 } else { attrs }) {
                    if let Some((k, v)) = attr.split_once(':') {
                        let v = value(v);
                        match k.trim() {
                            "style.stroke" => style.stroke = Some(v),
                            "style.stroke-width" => style.stroke_width = v.parse().ok(),
                            "style.animated" => style.animated = v == "true",
                            _ => {}
                        }
                    }
                }
                self.graph.arrows.push(ArrowData {
                    shape_ids,
                    label: (!label.is_empty()).then_some(label),
                    direction: ArrowDirection::from_d2_str(sep),
                    style,
                });
                continue;
            }
            if !line.contains(':') && scope.is_empty() {
                continue;
            }
            let path = if scope.is_empty() {
                head.to_owned()
            } else {
                format!("{scope}.{head}")
            };
            let i = self.ensure(&path)?;
            let current = &self.graph.shapes[i];
            let mut shape = parse_shape(head.rsplit('.').next()?, rhs);
            shape.id = current.id.clone();
            shape.parent_id = current.parent_id.clone();
            let nested = matches!(shape.kind, ShapeKind::Basic(_));
            if !nested
                && self
                    .graph
                    .shapes
                    .iter()
                    .any(|s| s.parent_id.as_ref() == Some(&shape.id))
            {
                return None;
            }
            self.graph.shapes[i] = shape;
            if nested {
                self.scope(&path, block(rhs).1)?;
            }
        }
        Some(())
    }
}
pub(crate) fn parse(d2_code: &str) -> Option<ParsedGraph> {
    let mut parser = Parser::default();
    parser.scope("", d2_code)?;
    let graph = parser.graph;
    (!graph.shapes.is_empty()).then_some(graph)
}

pub(crate) fn spawn_import(
    commands: &mut Commands,
    arrow_assets: &ArrowHeadAssets,
    graph: ParsedGraph,
) {
    let ParsedGraph {
        mut shapes,
        arrows: parsed_arrows,
    } = graph;
    let positions = if shapes.iter().any(|s| s.parent_id.is_some()) {
        super::container::initial_positions(&mut shapes)
    } else {
        default()
    };
    let mut left = -(shapes.iter().map(|s| s.size.x).sum::<f32>()
        + 35. * shapes.len().saturating_sub(1) as f32)
        * 0.5;
    let mut id_to_entity = Vec::with_capacity(shapes.len());
    for (idx, shape) in shapes.into_iter().enumerate() {
        let x = left + shape.size.x * 0.5;
        left += shape.size.x + 35.;
        let y = if idx % 2 == 0 { 20. } else { -20. };
        let z = (idx + 1) as f32 * 10.;
        let id = shape.id.clone();
        let pos = positions.get(&id).copied().unwrap_or(Vec2::new(x, y));
        let ent = spawn_draggable_shape(commands, pos, shape);
        commands
            .entity(ent)
            .insert(Transform::from_translation(pos.extend(z)));
        id_to_entity.push((id, ent));
    }

    for ArrowData {
        shape_ids: ids,
        label,
        direction,
        style,
    } in parsed_arrows
    {
        let nodes: Vec<ArrowNode> = ids
            .into_iter()
            .filter_map(|id| {
                id_to_entity
                    .iter()
                    .find(|(eid, _)| eid == &id)
                    .map(|(_, ent)| ArrowNode {
                        entity: *ent,
                        shape_id: id,
                    })
            })
            .collect();
        if nodes.len() >= 2 {
            spawn_styled_arrow(
                commands,
                arrow_assets,
                CanvasArrow {
                    nodes,
                    label,
                    direction,
                    style,
                },
            );
        }
    }
}

/// 從 localStorage 讀取儲存的 D2 source code
pub fn get_saved_d2_code() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        (|| {
            let window = web_sys::window()?;
            let storage = window.local_storage().ok()??;
            storage.get("vut_d2_source_code").ok()?
        })()
        .unwrap_or_default()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        "".to_string()
    }
}

pub fn spawn_initial_canvas(mut commands: Commands, arrow_assets: Res<ArrowHeadAssets>) {
    let loaded_code = get_saved_d2_code();
    if let Some(graph) = parse(&loaded_code) {
        spawn_import(&mut commands, &arrow_assets, graph);
    }
}

#[cfg(test)]
#[test]
fn mixed_class_members_keep_order_and_basic_shapes_keep_kind() {
    use crate::canvas::shape::{BasicShapeKind, ClassMember, ShapeKind};
    let graph =
        parse("a: {shape: class; f(): int; x: string; g(): bool}\nb: {shape: circle}").unwrap();
    let ShapeKind::Class(c) = &graph.shapes[0].kind else {
        panic!()
    };
    assert!(matches!(
        c.members.as_slice(),
        [
            ClassMember::Method(_),
            ClassMember::Field(_),
            ClassMember::Method(_)
        ]
    ));
    let ShapeKind::Basic(b) = &graph.shapes[1].kind else {
        panic!()
    };
    assert_eq!(b.kind, BasicShapeKind::Circle);
    for shape in graph.shapes {
        assert_eq!(parse(&shape.to_string()).unwrap().shapes, vec![shape]);
    }
}
