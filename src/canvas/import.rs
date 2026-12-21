use bevy::prelude::*;

use super::arrow::{ArrowHeadAssets, ArrowHeadVisual, ArrowLabelVisual, spawn_canvas_arrow};
use super::shape::{CanvasShape, spawn_draggable_shape};
use super::{ArrowNode, CanvasArrow};
use crate::windows::safe_despawn;

/// D2 Code 匯入介面：解析 D2 語法中的節點與箭頭並在畫布上自動生成
pub fn import_d2_code_to_canvas(
    commands: &mut Commands,
    arrow_assets: &ArrowHeadAssets,
    d2_code: &str,
    existing_shapes: Option<&Query<Entity, With<CanvasShape>>>,
    existing_arrows: Option<
        &Query<(Entity, Option<&ArrowHeadVisual>, Option<&ArrowLabelVisual>), With<CanvasArrow>>,
    >,
) {
    if let Some(q) = existing_shapes {
        for ent in q {
            safe_despawn(commands, ent);
        }
    }
    if let Some(aq) = existing_arrows {
        for (ent, heads, lbl) in aq {
            if let Some(h) = heads {
                for &he in &h.0 {
                    safe_despawn(commands, he);
                }
            }
            if let Some(l) = lbl {
                safe_despawn(commands, l.0);
            }
            safe_despawn(commands, ent);
        }
    }

    let palette = [
        Color::srgb(0.28, 0.56, 0.90),
        Color::srgb(0.88, 0.42, 0.32),
        Color::srgb(0.28, 0.72, 0.50),
        Color::srgb(0.62, 0.44, 0.88),
        Color::srgb(0.86, 0.64, 0.24),
    ];

    let mut parsed_shapes: Vec<(String, String, String)> = Vec::new();
    let mut parsed_arrows: Vec<(Vec<String>, Option<String>)> = Vec::new();
    let mut brace_depth: i32 = 0;

    for raw_line in d2_code.lines() {
        let line = raw_line.trim();
        let open_count = line.chars().filter(|&c| c == '{').count() as i32;
        let close_count = line.chars().filter(|&c| c == '}').count() as i32;

        if brace_depth == 0 && !line.is_empty() && !line.starts_with('#') {
            if line.contains("->") {
                let (chain_part, label_opt) = if let Some((lhs, rhs)) = line.split_once(':') {
                    let lbl = rhs
                        .trim()
                        .split('{')
                        .next()
                        .unwrap_or("")
                        .trim()
                        .trim_matches('"')
                        .replace("\\\"", "\"");
                    (lhs.trim(), if lbl.is_empty() { None } else { Some(lbl) })
                } else {
                    (line.split('{').next().unwrap_or("").trim(), None)
                };

                let ids: Vec<String> = chain_part
                    .split("->")
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();

                if ids.len() >= 2 {
                    for id in &ids {
                        if !parsed_shapes.iter().any(|(eid, _, _)| eid == id) {
                            parsed_shapes.push((id.clone(), id.clone(), "rectangle".to_string()));
                        }
                    }
                    parsed_arrows.push((ids, label_opt));
                }
            } else if !line.contains("<-") && !line.contains("--") {
                if let Some((lhs, rhs)) = line.split_once(':') {
                    let id = lhs.trim();
                    let rhs = rhs.trim();
                    if !id.is_empty() && id != "direction" && id != "vars" && !id.contains('.') {
                        let mut kind = "rectangle".to_string();
                        let label_part =
                            if let Some((before_brace, inside_brace)) = rhs.split_once('{') {
                                let inner = inside_brace.trim_end_matches('}').trim();
                                if let Some((_, k_val)) = inner.split_once("shape:") {
                                    let parsed_k = k_val.trim().trim_matches('"');
                                    if !parsed_k.is_empty() {
                                        kind = parsed_k.to_string();
                                    }
                                }
                                before_brace.trim()
                            } else {
                                rhs
                            };

                        let label = if label_part.is_empty() {
                            id.to_string()
                        } else {
                            label_part.trim_matches('"').replace("\\\"", "\"")
                        };

                        if !parsed_shapes.iter().any(|(eid, _, _)| eid == id) {
                            parsed_shapes.push((id.to_string(), label, kind));
                        }
                    }
                }
            }
        }

        brace_depth = (brace_depth + open_count - close_count).max(0);
    }
    let count = parsed_shapes.len();
    let spacing_x = 165.0;
    let start_x = -((count.saturating_sub(1) as f32) * spacing_x) * 0.5;
    let default_size = super::shape::DEFAULT_SHAPE_SIZE;
    let mut id_to_entity: Vec<(String, Entity)> = Vec::with_capacity(count);

    for (idx, (id, label, kind)) in parsed_shapes.into_iter().enumerate() {
        let x = start_x + idx as f32 * spacing_x;
        let y = if idx % 2 == 0 { 20.0 } else { -20.0 };
        let color = palette[idx % palette.len()];
        let z = (idx + 1) as f32 * 10.0;

        let ent = spawn_draggable_shape(
            commands,
            Vec2::new(x, y),
            default_size,
            color,
            &id,
            &label,
            &kind,
        );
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
    import_d2_code_to_canvas(&mut commands, &arrow_assets, &loaded_code, None, None);
}
