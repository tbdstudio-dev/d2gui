use super::{
    ArrowNode, CanvasShape,
    arrow::{ArrowHeadAssets, spawn_canvas_arrow},
    shape::{ClassMember, ShapeKind, SqlColumn},
    spawn_draggable_shape,
};
use bevy::prelude::*;

#[derive(Default)]
pub(crate) struct ParsedGraph {
    shapes: Vec<CanvasShape>,
    arrows: Vec<(Vec<String>, Option<String>)>,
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
    if !matches!(shape.kind, ShapeKind::Basic(_)) {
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

pub(crate) fn parse(d2_code: &str) -> Option<ParsedGraph> {
    let mut graph = ParsedGraph::default();
    for line in statements(d2_code) {
        let (head, label) = line.split_once(':').unwrap_or((&line, ""));
        let head = head.trim();
        if head.contains("->") {
            let ids: Vec<String> = block(head)
                .0
                .split("->")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect();
            if ids.len() < 2 {
                continue;
            }
            for id in &ids {
                if !graph.shapes.iter().any(|s| s.id == *id) {
                    graph.shapes.push(CanvasShape::new(
                        id.clone(),
                        id.clone(),
                        ShapeKind::default(),
                    ));
                }
            }
            let label = value(block(label).0);
            graph
                .arrows
                .push((ids, (!label.is_empty()).then_some(label)));
        } else if line.contains(':')
            && !matches!(head, "" | "direction" | "vars")
            && !head.contains('.')
            && !head.contains("<-")
            && !head.contains("--")
        {
            let shape = parse_shape(head, label);
            if let Some(existing) = graph.shapes.iter_mut().find(|s| s.id == head) {
                *existing = shape;
            } else {
                graph.shapes.push(shape);
            }
        }
    }
    (!graph.shapes.is_empty()).then_some(graph)
}

pub(crate) fn spawn_import(
    commands: &mut Commands,
    arrow_assets: &ArrowHeadAssets,
    graph: ParsedGraph,
) {
    let ParsedGraph {
        shapes,
        arrows: parsed_arrows,
    } = graph;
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
        let ent = spawn_draggable_shape(commands, Vec2::new(x, y), shape);
        commands.entity(ent).insert(Transform::from_xyz(x, y, z));
        id_to_entity.push((id, ent));
    }

    for (ids, label_opt) in parsed_arrows {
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
            spawn_canvas_arrow(commands, arrow_assets, nodes, label_opt);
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
