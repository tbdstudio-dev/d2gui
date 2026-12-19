use bevy::prelude::*;
use bevy::text::FontSize;
use bevy::window::PrimaryWindow;
use std::fmt;

use super::{CanvasShape, CanvasToolMode};
use crate::ui::dropdown::{DropdownPortal, is_cursor_over_dropdown};
use crate::windows::arrow_editor_modal::ArrowEditorWindow;
use crate::windows::safe_despawn;

#[derive(Event, Debug, Clone, Copy)]
pub struct OpenArrowEditorEvent(pub Entity);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArrowNode {
    pub entity: Entity,
    pub shape_id: String,
}

#[derive(Component, Clone, Debug)]
pub struct CanvasArrow {
    pub nodes: Vec<ArrowNode>,
    pub label: Option<String>,
}

impl fmt::Display for CanvasArrow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.nodes.len() < 2 {
            return Ok(());
        }
        let chain = self
            .nodes
            .iter()
            .map(|n| n.shape_id.as_str())
            .collect::<Vec<_>>()
            .join(" -> ");
        match &self.label {
            Some(label) if !label.is_empty() => write!(f, "{}: {}", chain, label),
            _ => write!(f, "{}", chain),
        }
    }
}

#[derive(Component)]
pub struct ArrowHeadVisual(pub Vec<Entity>);

#[derive(Component)]
pub struct ArrowLabelVisual(pub Entity);

#[derive(Component)]
pub struct ArrowLineVisual(pub Vec<Entity>);

#[derive(Resource)]
pub struct ArrowHeadAssets {
    pub mesh: Handle<Mesh>,
    pub line_mesh: Handle<Mesh>,
    pub material: Handle<ColorMaterial>,
    pub selected_material: Handle<ColorMaterial>,
}

pub fn setup_arrow_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let tri = Triangle2d::new(Vec2::ZERO, Vec2::new(-12.0, 6.0), Vec2::new(-12.0, -6.0));
    commands.insert_resource(ArrowHeadAssets {
        mesh: meshes.add(tri),
        line_mesh: meshes.add(Rectangle::new(1.0, 1.0)),
        material: materials.add(ColorMaterial::from_color(Color::srgb(0.88, 0.92, 0.98))),
        selected_material: materials.add(ColorMaterial::from_color(Color::srgb(1.0, 0.80, 0.20))),
    });
}

pub fn spawn_canvas_arrow(
    commands: &mut Commands,
    assets: &ArrowHeadAssets,
    nodes: Vec<ArrowNode>,
    label: Option<String>,
) -> Entity {
    let seg_count = nodes.len().saturating_sub(1);
    let heads = (0..seg_count)
        .map(|_| {
            commands
                .spawn((
                    Mesh2d(assets.mesh.clone()),
                    MeshMaterial2d(assets.material.clone()),
                    Transform::from_xyz(0.0, 0.0, 2.0),
                    Visibility::Hidden,
                    Pickable::IGNORE,
                ))
                .id()
        })
        .collect();

    // 每個線段預先建立 4 條線段 Mesh（一般線段用 1 條，自循環折線用 4 條），Z = 1.0 確保永遠在最底層
    let lines = (0..seg_count * 4)
        .map(|_| {
            commands
                .spawn((
                    Mesh2d(assets.line_mesh.clone()),
                    MeshMaterial2d(assets.material.clone()),
                    Transform::from_xyz(0.0, 0.0, 1.0),
                    Visibility::Hidden,
                    Pickable::IGNORE,
                ))
                .id()
        })
        .collect();

    let lbl_ent = commands
        .spawn((
            Text2d::new(label.clone().unwrap_or_default()),
            TextFont {
                font_size: FontSize::Px(13.0),
                ..default()
            },
            TextColor(Color::srgb(0.95, 0.96, 1.0)),
            Transform::from_xyz(0.0, 0.0, 3.0),
            Visibility::Hidden,
            Pickable::IGNORE,
        ))
        .id();

    let arrow_ent = commands
        .spawn((
            CanvasArrow { nodes, label },
            ArrowHeadVisual(heads),
            ArrowLabelVisual(lbl_ent),
            ArrowLineVisual(lines),
        ))
        .id();

    // 註冊銷毀監聽：當箭頭被 despawn 時，自動連帶清理線條、三角形與標籤實體
    commands.entity(arrow_ent).observe(
        |despawn: On<Despawn<CanvasArrow>>,
         mut cmds: Commands,
         h_q: Query<&ArrowHeadVisual>,
         l_q: Query<&ArrowLabelVisual>,
         ln_q: Query<&ArrowLineVisual>| {
            if let Ok(h) = h_q.get(despawn.entity) {
                for &e in &h.0 {
                    safe_despawn(&mut cmds, e);
                }
            }
            if let Ok(l) = l_q.get(despawn.entity) {
                safe_despawn(&mut cmds, l.0);
            }
            if let Ok(ln) = ln_q.get(despawn.entity) {
                for &e in &ln.0 {
                    safe_despawn(&mut cmds, e);
                }
            }
        },
    );

    arrow_ent
}

pub fn detect_arrow_click(
    buttons: Res<ButtonInput<MouseButton>>,
    mode: Res<CanvasToolMode>,
    arrow_win_q: Query<(), With<ArrowEditorWindow>>,
    shape_win_q: Query<(), With<crate::windows::shape_editor_modal::ShapeEditorWindow>>,
    dropdown_q: Query<(&Node, &ComputedNode, &UiGlobalTransform), With<DropdownPortal>>,
    window_q: Query<&Window, With<PrimaryWindow>>,
    camera_q: Query<(&Camera, &GlobalTransform)>,
    arrows: Query<(Entity, &CanvasArrow)>,
    shapes: Query<(&Transform, &CanvasShape)>,
    mut commands: Commands,
) {
    if !arrow_win_q.is_empty() || !shape_win_q.is_empty() {
        return;
    }
    if *mode != CanvasToolMode::SelectAndDrag || !buttons.just_pressed(MouseButton::Left) {
        return;
    }
    if let Ok(win) = window_q.single() {
        if is_cursor_over_dropdown(win, &dropdown_q) {
            return;
        }
    }
    let Some(cursor) = cursor_world(&window_q, &camera_q) else {
        return;
    };

    for (entity, arrow) in &arrows {
        let mut loop_idx = 0usize;
        for pair in arrow.nodes.windows(2) {
            let hit = if pair[0].entity == pair[1].entity {
                shapes.get(pair[0].entity).ok().is_some_and(|(tf, sh)| {
                    let pts = self_loop_pts(tf, sh, loop_idx);
                    loop_idx += 1;
                    pts.windows(2)
                        .any(|s| 8.0 >= dist_to_seg(cursor, s[0], s[1]))
                })
            } else {
                loop_idx = 0;
                match (shapes.get(pair[0].entity), shapes.get(pair[1].entity)) {
                    (Ok(a), Ok(b)) => {
                        seg_ends(a, b).is_some_and(|(s, e)| 8.0 >= dist_to_seg(cursor, s, e))
                    }
                    _ => false,
                }
            };
            if hit {
                commands.trigger(OpenArrowEditorEvent(entity));
                return;
            }
        }
    }
}
pub fn update_and_draw_canvas_arrows(
    mut gizmos: Gizmos,
    mode: Res<CanvasToolMode>,
    assets: Res<ArrowHeadAssets>,
    editor_q: Query<&ArrowEditorWindow>,
    arrows: Query<(
        Entity,
        &CanvasArrow,
        &ArrowHeadVisual,
        &ArrowLabelVisual,
        &ArrowLineVisual,
    )>,
    shapes: Query<(&Transform, &CanvasShape)>,
    mut visuals: Query<
        (
            &mut Transform,
            &mut Visibility,
            &mut MeshMaterial2d<ColorMaterial>,
        ),
        (Without<CanvasShape>, Without<Text2d>),
    >,
    mut labels: Query<
        (&mut Text2d, &mut Transform, &mut Visibility),
        (Without<CanvasShape>, Without<Mesh2d>),
    >,
    window_q: Query<&Window, With<PrimaryWindow>>,
    camera_q: Query<(&Camera, &GlobalTransform)>,
) {
    let selected_arrow = editor_q.single().ok().map(|w| w.arrow_entity);
    let (preview_col, active_col) = (Color::srgb(0.40, 0.78, 1.0), Color::srgb(1.0, 0.80, 0.20));

    // 連線模式下的即時預覽依然使用 Gizmos 繪製在最上層方便操作
    if let CanvasToolMode::ConnectArrow(ref active) = *mode {
        for (i, &ent) in active.iter().enumerate() {
            if let Ok((tf, sh)) = shapes.get(ent) {
                let pos = tf.translation.truncate();
                let col = if i + 1 == active.len() {
                    active_col
                } else {
                    preview_col
                };
                gizmos.rect_2d(pos, sh.size + Vec2::splat(8.0), col);
            }
        }
        let mut loop_idx = 0usize;
        for pair in active.windows(2) {
            if pair[0] == pair[1] {
                if let Ok((tf, sh)) = shapes.get(pair[0]) {
                    let pts = self_loop_pts(tf, sh, loop_idx);
                    for w in pts.windows(2) {
                        gizmos.line_2d(w[0], w[1], preview_col);
                    }
                    loop_idx += 1;
                }
            } else {
                loop_idx = 0;
                if let (Ok(a), Ok(b)) = (shapes.get(pair[0]), shapes.get(pair[1])) {
                    if let Some((s, e)) = seg_ends(a, b) {
                        gizmos.line_2d(s, e, preview_col);
                    }
                }
            }
        }
        if let (Some(&last), Some(cursor)) = (active.last(), cursor_world(&window_q, &camera_q)) {
            if let Ok((tf, sh)) = shapes.get(last) {
                let pos = tf.translation.truncate();
                let dir = cursor - pos;
                if dir.length_squared() > 1.0 {
                    gizmos.line_2d(clip_edge(pos, dir, sh.size * 0.5), cursor, active_col);
                    gizmos.circle_2d(cursor, 4.0, active_col);
                }
            }
        }
    }

    // 已建立的箭頭使用 Mesh2d 繪製於 Z = 1.0 ~ 3.0，保證位於所有 Shape (Z >= 10.0) 的最底層
    for (arrow_ent, arrow, head_vis, lbl_vis, line_vis) in &arrows {
        let is_selected = selected_arrow == Some(arrow_ent);
        let target_mat = if is_selected {
            assets.selected_material.clone()
        } else {
            assets.material.clone()
        };
        let thickness = if is_selected { 3.0 } else { 2.0 };
        let mut loop_idx = 0usize;
        let mut midpoints = Vec::new();

        for (seg_idx, (pair, &h_ent)) in arrow.nodes.windows(2).zip(head_vis.0.iter()).enumerate() {
            let line_slot = &line_vis.0[seg_idx * 4..(seg_idx + 1) * 4];
            for &le in line_slot {
                if let Ok((_, mut lvis, _)) = visuals.get_mut(le) {
                    *lvis = Visibility::Hidden;
                }
            }

            if pair[0].entity == pair[1].entity {
                match shapes.get(pair[0].entity) {
                    Ok((tf, sh)) => {
                        let pts = self_loop_pts(tf, sh, loop_idx);
                        midpoints.push(pts[2] + Vec2::new(0.0, 12.0));
                        let end_pt = pts[4] + Vec2::Y * 8.0;
                        let loop_pts = [pts[0], pts[1], pts[2], pts[3], end_pt];

                        for (w_idx, w) in loop_pts.windows(2).enumerate() {
                            if let Some(&le) = line_slot.get(w_idx) {
                                if let Ok((mut ltf, mut lvis, mut lmat)) = visuals.get_mut(le) {
                                    place_line_mesh(&mut ltf, w[0], w[1], thickness, 1.0);
                                    lmat.0 = target_mat.clone();
                                    *lvis = Visibility::Inherited;
                                }
                            }
                        }

                        if let Ok((mut h_tf, mut vis, mut hmat)) = visuals.get_mut(h_ent) {
                            h_tf.translation = pts[4].extend(2.0);
                            h_tf.rotation = Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2);
                            hmat.0 = target_mat.clone();
                            *vis = Visibility::Inherited;
                        }
                        loop_idx += 1;
                    }
                    Err(_) => {
                        if let Ok((_, mut vis, _)) = visuals.get_mut(h_ent) {
                            *vis = Visibility::Hidden;
                        }
                    }
                }
            } else {
                loop_idx = 0;
                match (shapes.get(pair[0].entity), shapes.get(pair[1].entity)) {
                    (Ok(a), Ok(b)) => {
                        if let Some((s, e)) = seg_ends(a, b) {
                            midpoints.push((s + e) * 0.5 + Vec2::new(0.0, 12.0));
                            let dir = (e - s).normalize_or_zero();
                            let line_end = e - dir * 8.0;

                            if (line_end - s).dot(dir) > 0.0 {
                                if let Some(&le) = line_slot.first() {
                                    if let Ok((mut ltf, mut lvis, mut lmat)) = visuals.get_mut(le) {
                                        place_line_mesh(&mut ltf, s, line_end, thickness, 1.0);
                                        lmat.0 = target_mat.clone();
                                        *lvis = Visibility::Inherited;
                                    }
                                }
                            }

                            if let Ok((mut h_tf, mut vis, mut hmat)) = visuals.get_mut(h_ent) {
                                h_tf.translation = e.extend(2.0);
                                h_tf.rotation = Quat::from_rotation_z(dir.y.atan2(dir.x));
                                hmat.0 = target_mat.clone();
                                *vis = Visibility::Inherited;
                            }
                        } else if let Ok((_, mut vis, _)) = visuals.get_mut(h_ent) {
                            *vis = Visibility::Hidden;
                        }
                    }
                    _ => {
                        if let Ok((_, mut vis, _)) = visuals.get_mut(h_ent) {
                            *vis = Visibility::Hidden;
                        }
                    }
                }
            }
        }

        if let Ok((mut t2d, mut l_tf, mut l_vis)) = labels.get_mut(lbl_vis.0) {
            match (&arrow.label, midpoints.get(midpoints.len() / 2)) {
                (Some(txt), Some(&pos)) if !txt.is_empty() => {
                    if t2d.0 != *txt {
                        t2d.0 = txt.clone();
                    }
                    l_tf.translation = pos.extend(3.0);
                    *l_vis = Visibility::Inherited;
                }
                _ => *l_vis = Visibility::Hidden,
            }
        }
    }
}

fn place_line_mesh(tf: &mut Transform, start: Vec2, end: Vec2, thickness: f32, z: f32) {
    let delta = end - start;
    let len = delta.length();
    let mid = (start + end) * 0.5;
    tf.translation = mid.extend(z);
    tf.rotation = Quat::from_rotation_z(delta.y.atan2(delta.x));
    tf.scale = Vec3::new(len, thickness, 1.0);
}

fn cursor_world(
    window_q: &Query<&Window, With<PrimaryWindow>>,
    camera_q: &Query<(&Camera, &GlobalTransform)>,
) -> Option<Vec2> {
    let (Ok(win), Ok((cam, cam_tf))) = (window_q.single(), camera_q.single()) else {
        return None;
    };
    cam.viewport_to_world_2d(cam_tf, win.cursor_position()?)
        .ok()
}

fn seg_ends(a: (&Transform, &CanvasShape), b: (&Transform, &CanvasShape)) -> Option<(Vec2, Vec2)> {
    let (pa, pb) = (a.0.translation.truncate(), b.0.translation.truncate());
    let dir = pb - pa;
    if 1.0 > dir.length_squared() {
        return None;
    }
    let (ha, hb) = (a.1.size * 0.5, b.1.size * 0.5);
    let (s, e) = (clip_edge(pa, dir, ha), clip_edge(pb, -dir, hb));
    ((e - s).dot(dir) > 0.0).then_some((s, e))
}

fn self_loop_pts(tf: &Transform, sh: &CanvasShape, idx: usize) -> [Vec2; 5] {
    let pos = tf.translation.truncate();
    let h = sh.size * 0.5;
    let exp = 28.0 + (idx as f32) * 16.0;
    let yo = (h.y * 0.45 - (idx as f32) * 12.0).max(-h.y * 0.7);
    let xo = (h.x * 0.35 - (idx as f32) * 12.0).max(-h.x * 0.7);
    [
        pos + Vec2::new(h.x, yo),
        pos + Vec2::new(h.x + exp, yo),
        pos + Vec2::new(h.x + exp, h.y + exp),
        pos + Vec2::new(xo, h.y + exp),
        pos + Vec2::new(xo, h.y),
    ]
}

fn dist_to_seg(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_squared();
    if 1e-4 >= len_sq {
        return p.distance(a);
    }
    p.distance(a + ab * ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0))
}

fn clip_edge(center: Vec2, dir: Vec2, half: Vec2) -> Vec2 {
    let tx = if dir.x.abs() > 1e-4 {
        half.x / dir.x.abs()
    } else {
        f32::INFINITY
    };
    let ty = if dir.y.abs() > 1e-4 {
        half.y / dir.y.abs()
    } else {
        f32::INFINITY
    };
    center + dir * tx.min(ty)
}
