use bevy::prelude::*;
use bevy::text::FontSize;
use bevy::window::PrimaryWindow;
use std::fmt;

use super::{CanvasShape, CanvasToolMode};
use crate::windows::arrow_editor_modal::ArrowEditorWindow;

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

#[derive(Resource)]
pub struct ArrowHeadAssets {
    pub mesh: Handle<Mesh>,
    pub material: Handle<ColorMaterial>,
}

pub fn setup_arrow_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let tri = Triangle2d::new(Vec2::ZERO, Vec2::new(-12.0, 6.0), Vec2::new(-12.0, -6.0));
    commands.insert_resource(ArrowHeadAssets {
        mesh: meshes.add(tri),
        material: materials.add(Color::srgb(0.88, 0.92, 0.98)),
    });
}

pub fn spawn_canvas_arrow(
    commands: &mut Commands,
    assets: &ArrowHeadAssets,
    nodes: Vec<ArrowNode>,
    label: Option<String>,
) -> Entity {
    let heads = (0..nodes.len().saturating_sub(1))
        .map(|_| {
            commands
                .spawn((
                    Mesh2d(assets.mesh.clone()),
                    MeshMaterial2d(assets.material.clone()),
                    Transform::from_xyz(0.0, 0.0, 2.0),
                    Visibility::Hidden,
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
    commands
        .spawn((
            CanvasArrow { nodes, label },
            ArrowHeadVisual(heads),
            ArrowLabelVisual(lbl_ent),
        ))
        .id()
}

pub fn detect_arrow_click(
    buttons: Res<ButtonInput<MouseButton>>,
    mode: Res<CanvasToolMode>,
    arrow_win_q: Query<(), With<ArrowEditorWindow>>,
    shape_win_q: Query<(), With<crate::windows::shape_editor_modal::ShapeEditorWindow>>,
    window_q: Query<&Window, With<PrimaryWindow>>,
    camera_q: Query<(&Camera, &GlobalTransform)>,
    arrows: Query<(Entity, &CanvasArrow)>,
    shapes: Query<(&Transform, &Sprite), With<CanvasShape>>,
    mut commands: Commands,
) {
    if !arrow_win_q.is_empty() || !shape_win_q.is_empty() {
        return;
    }
    if *mode != CanvasToolMode::SelectAndDrag || !buttons.just_pressed(MouseButton::Left) {
        return;
    }
    let Some(cursor) = cursor_world(&window_q, &camera_q) else {
        return;
    };

    for (entity, arrow) in &arrows {
        let mut loop_idx = 0usize;
        for pair in arrow.nodes.windows(2) {
            let hit = if pair[0].entity == pair[1].entity {
                shapes.get(pair[0].entity).ok().is_some_and(|(tf, sp)| {
                    let pts = self_loop_pts(tf, sp, loop_idx);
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
    editor_q: Query<&ArrowEditorWindow>,
    arrows: Query<(Entity, &CanvasArrow, &ArrowHeadVisual, &ArrowLabelVisual)>,
    shapes: Query<(&Transform, &Sprite), With<CanvasShape>>,
    mut heads: Query<(&mut Transform, &mut Visibility), (Without<CanvasShape>, Without<Text2d>)>,
    mut labels: Query<
        (&mut Text2d, &mut Transform, &mut Visibility),
        (Without<CanvasShape>, Without<Mesh2d>),
    >,
    window_q: Query<&Window, With<PrimaryWindow>>,
    camera_q: Query<(&Camera, &GlobalTransform)>,
) {
    let selected_arrow = editor_q.single().ok().map(|w| w.arrow_entity);
    let (preview_col, active_col, line_col) = (
        Color::srgb(0.40, 0.78, 1.0),
        Color::srgb(1.0, 0.80, 0.20),
        Color::srgb(0.88, 0.92, 0.98),
    );

    if let CanvasToolMode::ConnectArrow(ref active) = *mode {
        for (i, &ent) in active.iter().enumerate() {
            if let Ok((tf, sp)) = shapes.get(ent) {
                let sz = sp.custom_size.unwrap_or(Vec2::new(100.0, 80.0));
                let pos = tf.translation.truncate();
                let col = if i + 1 == active.len() {
                    active_col
                } else {
                    preview_col
                };
                gizmos.rect_2d(pos, sz + Vec2::splat(8.0), col);
            }
        }
        let mut loop_idx = 0usize;
        for pair in active.windows(2) {
            if pair[0] == pair[1] {
                if let Ok((tf, sp)) = shapes.get(pair[0]) {
                    draw_loop(&mut gizmos, tf, sp, loop_idx, preview_col, false, None);
                    loop_idx += 1;
                }
            } else {
                loop_idx = 0;
                if let (Ok(a), Ok(b)) = (shapes.get(pair[0]), shapes.get(pair[1])) {
                    draw_seg(&mut gizmos, a, b, preview_col, false, None);
                }
            }
        }
        if let (Some(&last), Some(cursor)) = (active.last(), cursor_world(&window_q, &camera_q)) {
            if let Ok((tf, sp)) = shapes.get(last) {
                let pos = tf.translation.truncate();
                let dir = cursor - pos;
                if dir.length_squared() > 1.0 {
                    let half = sp.custom_size.unwrap_or(Vec2::new(100.0, 80.0)) * 0.5;
                    gizmos.line_2d(clip_edge(pos, dir, half), cursor, active_col);
                    gizmos.circle_2d(cursor, 4.0, active_col);
                }
            }
        }
    }

    for (arrow_ent, arrow, head_vis, lbl_vis) in &arrows {
        let is_selected = selected_arrow == Some(arrow_ent);
        let col = if is_selected { active_col } else { line_col };
        let mut loop_idx = 0usize;
        let mut midpoints = Vec::new();

        for (pair, &h_ent) in arrow.nodes.windows(2).zip(head_vis.0.iter()) {
            let Ok((mut h_tf, mut vis)) = heads.get_mut(h_ent) else {
                continue;
            };
            if pair[0].entity == pair[1].entity {
                match shapes.get(pair[0].entity) {
                    Ok((tf, sp)) => {
                        let pts = self_loop_pts(tf, sp, loop_idx);
                        midpoints.push(pts[2] + Vec2::new(0.0, 12.0));
                        draw_loop(
                            &mut gizmos,
                            tf,
                            sp,
                            loop_idx,
                            col,
                            is_selected,
                            Some((&mut h_tf, &mut vis)),
                        );
                        loop_idx += 1;
                    }
                    Err(_) => *vis = Visibility::Hidden,
                }
            } else {
                loop_idx = 0;
                match (shapes.get(pair[0].entity), shapes.get(pair[1].entity)) {
                    (Ok(a), Ok(b)) => {
                        if let Some((s, e)) = seg_ends(a, b) {
                            midpoints.push((s + e) * 0.5 + Vec2::new(0.0, 12.0));
                        }
                        draw_seg(
                            &mut gizmos,
                            a,
                            b,
                            col,
                            is_selected,
                            Some((&mut h_tf, &mut vis)),
                        );
                    }
                    _ => *vis = Visibility::Hidden,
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

fn seg_ends(a: (&Transform, &Sprite), b: (&Transform, &Sprite)) -> Option<(Vec2, Vec2)> {
    let (pa, pb) = (a.0.translation.truncate(), b.0.translation.truncate());
    let dir = pb - pa;
    if 1.0 > dir.length_squared() {
        return None;
    }
    let ha = a.1.custom_size.unwrap_or(Vec2::new(100.0, 80.0)) * 0.5;
    let hb = b.1.custom_size.unwrap_or(Vec2::new(100.0, 80.0)) * 0.5;
    let (s, e) = (clip_edge(pa, dir, ha), clip_edge(pb, -dir, hb));
    ((e - s).dot(dir) > 0.0).then_some((s, e))
}

fn self_loop_pts(tf: &Transform, sp: &Sprite, idx: usize) -> [Vec2; 5] {
    let pos = tf.translation.truncate();
    let h = sp.custom_size.unwrap_or(Vec2::new(100.0, 80.0)) * 0.5;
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

fn draw_seg(
    gizmos: &mut Gizmos,
    a: (&Transform, &Sprite),
    b: (&Transform, &Sprite),
    col: Color,
    hi: bool,
    head: Option<(&mut Transform, &mut Visibility)>,
) {
    let Some((s, e)) = seg_ends(a, b) else {
        if let Some((_, vis)) = head {
            *vis = Visibility::Hidden;
        }
        return;
    };
    let dir = (e - s).normalize_or_zero();
    let end = if head.is_some() { e - dir * 8.0 } else { e };
    if (end - s).dot(dir) > 0.0 {
        gizmos.line_2d(s, end, col);
        if hi {
            let p = Vec2::new(-dir.y, dir.x) * 3.0;
            gizmos.line_2d(s + p, end + p, Color::srgba(1.0, 0.80, 0.20, 0.45));
            gizmos.line_2d(s - p, end - p, Color::srgba(1.0, 0.80, 0.20, 0.45));
        }
    }
    if let Some((htf, vis)) = head {
        htf.translation = e.extend(2.0);
        htf.rotation = Quat::from_rotation_z(dir.y.atan2(dir.x));
        *vis = Visibility::Inherited;
    }
}

fn draw_loop(
    gizmos: &mut Gizmos,
    tf: &Transform,
    sp: &Sprite,
    idx: usize,
    col: Color,
    hi: bool,
    head: Option<(&mut Transform, &mut Visibility)>,
) {
    let [p0, p1, p2, p3, end] = self_loop_pts(tf, sp, idx);
    let pts = [
        p0,
        p1,
        p2,
        p3,
        if head.is_some() {
            end + Vec2::Y * 8.0
        } else {
            end
        },
    ];
    for w in pts.windows(2) {
        gizmos.line_2d(w[0], w[1], col);
        if hi {
            let d = (w[1] - w[0]).normalize_or_zero();
            let p = Vec2::new(-d.y, d.x) * 3.0;
            gizmos.line_2d(w[0] + p, w[1] + p, Color::srgba(1.0, 0.80, 0.20, 0.45));
            gizmos.line_2d(w[0] - p, w[1] - p, Color::srgba(1.0, 0.80, 0.20, 0.45));
        }
    }
    if let Some((htf, vis)) = head {
        htf.translation = end.extend(2.0);
        htf.rotation = Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2);
        *vis = Visibility::Inherited;
    }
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
