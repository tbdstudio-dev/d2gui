use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use super::geometry::{clip_edge, cursor_world, parse_hex_color, seg_ends, self_loop_pts};
use super::{ArrowHeadAssets, ArrowHeadVisual, ArrowLabelVisual, ArrowLineVisual, CanvasArrow};
use crate::canvas::{CanvasShape, CanvasToolMode};
use crate::windows::arrow_editor_modal::ArrowEditorWindow;

pub fn update_and_draw_canvas_arrows(
    mut gizmos: Gizmos,
    mode: Res<CanvasToolMode>,
    mut assets: ResMut<ArrowHeadAssets>,
    mut materials: ResMut<Assets<ColorMaterial>>,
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

    // 連線模式即時預覽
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

    for (arrow_ent, arrow, head_vis, lbl_vis, line_vis) in &arrows {
        let is_selected = selected_arrow == Some(arrow_ent);
        let custom_color = arrow.style.stroke.as_deref().and_then(parse_hex_color);

        let target_mat = if is_selected {
            assets.selected_material.clone()
        } else if let Some(col) = custom_color {
            assets.get_or_insert_color(arrow.style.stroke.as_ref().unwrap(), col, &mut materials)
        } else {
            assets.material.clone()
        };

        let base_thickness = arrow
            .style
            .stroke_width
            .map(|w| (w as f32).clamp(1.5, 12.0))
            .unwrap_or(2.0);
        let thickness = if is_selected {
            base_thickness + 1.0
        } else {
            base_thickness
        };

        let has_start = arrow.direction.has_start_head();
        let has_end = arrow.direction.has_end_head();

        let mut loop_idx = 0usize;
        let mut midpoints = Vec::new();

        for (seg_idx, pair) in arrow.nodes.windows(2).enumerate() {
            let line_slot = &line_vis.0[seg_idx * 4..(seg_idx + 1) * 4];
            for &le in line_slot {
                if let Ok((_, mut lvis, _)) = visuals.get_mut(le) {
                    *lvis = Visibility::Hidden;
                }
            }
            let start_head_ent = head_vis.0.get(seg_idx * 2).copied();
            let end_head_ent = head_vis.0.get(seg_idx * 2 + 1).copied();
            for h_ent in [start_head_ent, end_head_ent].into_iter().flatten() {
                if let Ok((_, mut vis, _)) = visuals.get_mut(h_ent) {
                    *vis = Visibility::Hidden;
                }
            }

            if pair[0].entity == pair[1].entity {
                if let Ok((tf, sh)) = shapes.get(pair[0].entity) {
                    let pts = self_loop_pts(tf, sh, loop_idx);
                    midpoints.push(pts[2] + Vec2::new(0.0, 12.0));

                    let start_pt = if has_start {
                        pts[0] + Vec2::X * 8.0
                    } else {
                        pts[0]
                    };
                    let end_pt = if has_end {
                        pts[4] + Vec2::Y * 8.0
                    } else {
                        pts[4]
                    };
                    let loop_pts = [start_pt, pts[1], pts[2], pts[3], end_pt];

                    for (w_idx, w) in loop_pts.windows(2).enumerate() {
                        if let Some(&le) = line_slot.get(w_idx) {
                            if let Ok((mut ltf, mut lvis, mut lmat)) = visuals.get_mut(le) {
                                place_line_mesh(&mut ltf, w[0], w[1], thickness, 1.0);
                                lmat.0 = target_mat.clone();
                                *lvis = Visibility::Inherited;
                            }
                        }
                    }

                    if has_start {
                        if let Some(h_ent) = start_head_ent {
                            if let Ok((mut h_tf, mut vis, mut hmat)) = visuals.get_mut(h_ent) {
                                h_tf.translation = pts[0].extend(2.0);
                                h_tf.rotation = Quat::from_rotation_z(std::f32::consts::PI);
                                hmat.0 = target_mat.clone();
                                *vis = Visibility::Inherited;
                            }
                        }
                    }
                    if has_end {
                        if let Some(h_ent) = end_head_ent {
                            if let Ok((mut h_tf, mut vis, mut hmat)) = visuals.get_mut(h_ent) {
                                h_tf.translation = pts[4].extend(2.0);
                                h_tf.rotation = Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2);
                                hmat.0 = target_mat.clone();
                                *vis = Visibility::Inherited;
                            }
                        }
                    }
                    loop_idx += 1;
                }
            } else {
                loop_idx = 0;
                if let (Ok(a), Ok(b)) = (shapes.get(pair[0].entity), shapes.get(pair[1].entity)) {
                    if let Some((s, e)) = seg_ends(a, b) {
                        midpoints.push((s + e) * 0.5 + Vec2::new(0.0, 12.0));
                        let dir = (e - s).normalize_or_zero();
                        let line_start = if has_start { s + dir * 8.0 } else { s };
                        let line_end = if has_end { e - dir * 8.0 } else { e };

                        if (line_end - line_start).dot(dir) > 0.0 {
                            if let Some(&le) = line_slot.first() {
                                if let Ok((mut ltf, mut lvis, mut lmat)) = visuals.get_mut(le) {
                                    place_line_mesh(&mut ltf, line_start, line_end, thickness, 1.0);
                                    lmat.0 = target_mat.clone();
                                    *lvis = Visibility::Inherited;
                                }
                            }
                        }

                        if has_start {
                            if let Some(h_ent) = start_head_ent {
                                if let Ok((mut h_tf, mut vis, mut hmat)) = visuals.get_mut(h_ent) {
                                    h_tf.translation = s.extend(2.0);
                                    h_tf.rotation = Quat::from_rotation_z((-dir.y).atan2(-dir.x));
                                    hmat.0 = target_mat.clone();
                                    *vis = Visibility::Inherited;
                                }
                            }
                        }
                        if has_end {
                            if let Some(h_ent) = end_head_ent {
                                if let Ok((mut h_tf, mut vis, mut hmat)) = visuals.get_mut(h_ent) {
                                    h_tf.translation = e.extend(2.0);
                                    h_tf.rotation = Quat::from_rotation_z(dir.y.atan2(dir.x));
                                    hmat.0 = target_mat.clone();
                                    *vis = Visibility::Inherited;
                                }
                            }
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
