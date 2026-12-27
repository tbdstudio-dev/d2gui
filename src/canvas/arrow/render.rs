use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use super::geometry::{clip_edge, cursor_world, parse_hex_color, seg_ends, self_loop_pts};
use super::{ArrowHeadAssets, ArrowHeadVisual, ArrowLabelVisual, ArrowLineVisual, CanvasArrow};
use crate::canvas::{CanvasShape, CanvasToolMode};
use crate::windows::arrow_editor_modal::ArrowEditorWindow;

use super::{ArrowRoutes, CanvasHover, HOVER_COLOR, routes::Route};
pub(crate) fn update_and_draw_canvas_arrows(
    routes: Res<ArrowRoutes>,
    hover: Res<CanvasHover>,
    mut gizmos: Gizmos,
    mode: Res<CanvasToolMode>,
    mut assets: ResMut<ArrowHeadAssets>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    editor_q: Query<&ArrowEditorWindow>,
    arrows: Query<(
        Entity,
        AnyOf<(&CanvasArrow, &crate::canvas::future::FutureArrow)>,
        &ArrowHeadVisual,
        &ArrowLabelVisual,
        &ArrowLineVisual,
        Has<crate::canvas::action::boards::InheritedStep>,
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
        (&mut Text2d, &mut Transform, &mut Visibility, &mut TextColor),
        (Without<CanvasShape>, Without<Mesh2d>),
    >,
    window_q: Query<&Window, With<PrimaryWindow>>,
    camera_q: Query<(&Camera, &GlobalTransform)>,
) {
    let selected_arrow = editor_q.single().ok().map(|w| w.arrow_entity);
    let (preview_col, active_col) = (Color::srgb(0.40, 0.78, 1.0), Color::srgb(1.0, 0.80, 0.20));

    let invalid = super::DELETE_COLOR;
    let deleting = *mode == CanvasToolMode::Delete;
    let hover_color = if deleting { invalid } else { HOVER_COLOR };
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
                    let color = if hover.blocked { invalid } else { active_col };
                    gizmos.line_2d(clip_edge(pos, dir, sh.size * 0.5), cursor, color);
                    gizmos.circle_2d(cursor, 4.0, color);
                }
            }
        }
    }

    if let Some(entity) = hover.shape
        && let Ok((tf, shape)) = shapes.get(entity)
    {
        let pos = tf.translation.truncate();
        if let CanvasToolMode::ConnectArrow(_) = *mode {
            // Leave the selected outline visible when targeting a self-loop.
            let target = if hover.blocked {
                invalid
            } else {
                Color::srgb(0.28, 1.0, 0.62)
            };
            gizmos.rect_2d(pos, shape.size + Vec2::splat(14.), target);
            gizmos.rect_2d(pos, shape.size + Vec2::splat(18.), target.with_alpha(0.45));
        } else {
            gizmos.rect_2d(pos, shape.size + Vec2::splat(7.), hover_color);
        }
    }
    let mut outline = |entity| {
        if let Ok((tf, shape)) = shapes.get(entity) {
            gizmos.rect_2d(
                tf.translation.truncate(),
                shape.size + Vec2::splat(7.),
                HOVER_COLOR,
            );
        }
    };

    for (arrow_ent, arrow, head_vis, lbl_vis, line_vis, inherited) in &arrows {
        let Some(arrow) = arrow.0.or_else(|| arrow.1.map(|a| &a.0)) else {
            continue;
        };
        let is_selected = selected_arrow == Some(arrow_ent);
        let hovered = hover.arrow == Some(arrow_ent);
        if hovered && !deleting {
            for node in &arrow.nodes {
                outline(node.entity);
            }
        }
        let raised = hovered || is_selected;
        let line_z = if raised { 4. } else { 1. };
        let custom_color = arrow.style.stroke.as_deref().and_then(parse_hex_color);

        let target_mat = if inherited {
            let color = custom_color
                .unwrap_or(Color::srgb(0.88, 0.92, 0.98))
                .with_alpha(0.38);
            let key = format!(
                "inherited:{}",
                arrow.style.stroke.as_deref().unwrap_or_default()
            );
            assets.get_or_insert_color(&key, color, &mut materials)
        } else if is_selected {
            assets.selected_material.clone()
        } else if hovered && deleting {
            assets.delete_material.clone()
        } else if hovered {
            assets.hover_material.clone()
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
        let thickness = if raised {
            base_thickness + 2.5
        } else {
            base_thickness
        };

        let has_start = arrow.direction.has_start_head();
        let has_end = arrow.direction.has_end_head();

        let mut midpoints = Vec::new();
        for (i, lines) in line_vis.0.chunks_exact(4).enumerate() {
            let heads = &head_vis.0[i * 2..i * 2 + 2];
            for &entity in lines.iter().chain(heads) {
                if let Ok((_, mut vis, _)) = visuals.get_mut(entity) {
                    *vis = Visibility::Hidden;
                }
            }
            let Some(route) = routes.paths.get(&(arrow_ent, i)) else {
                continue;
            };
            let straight;
            let points: &[Vec2] = match route {
                Route::Straight(a, b) => {
                    midpoints.push((*a + *b) * 0.5 + Vec2::Y * 12.);
                    straight = [*a, *b];
                    &straight
                }
                Route::Loop(pts) => {
                    midpoints.push(pts[2] + Vec2::Y * 12.);
                    pts
                }
            };
            let last = points.len() - 1;
            for (j, pair) in points.windows(2).enumerate() {
                let dir = (pair[1] - pair[0]).normalize_or_zero();
                let start = if j == 0 && has_start {
                    pair[0] + dir * 8.
                } else {
                    pair[0]
                };
                let end = if j + 1 == last && has_end {
                    pair[1] - dir * 8.
                } else {
                    pair[1]
                };
                if (end - start).dot(dir) > 0.
                    && let Ok((mut tf, mut vis, mut mat)) = visuals.get_mut(lines[j])
                {
                    place_line_mesh(&mut tf, start, end, thickness, line_z);
                    mat.0 = target_mat.clone();
                    *vis = Visibility::Inherited;
                }
            }
            for (entity, show, tip, from) in [
                (heads[0], has_start, points[0], points[1]),
                (heads[1], has_end, points[last], points[last - 1]),
            ] {
                if show && let Ok((mut tf, mut vis, mut mat)) = visuals.get_mut(entity) {
                    tf.translation = tip.extend(line_z + 1.);
                    tf.rotation = Quat::from_rotation_z((tip - from).to_angle());
                    mat.0 = target_mat.clone();
                    *vis = Visibility::Inherited;
                }
            }
        }

        if let Ok((mut t2d, mut l_tf, mut l_vis, mut color)) = labels.get_mut(lbl_vis.0) {
            match (&arrow.label, midpoints.get(midpoints.len() / 2)) {
                (Some(txt), Some(&pos)) if !txt.is_empty() => {
                    if t2d.0 != *txt {
                        t2d.0 = txt.clone();
                    }
                    l_tf.translation = pos.extend(line_z + 2.);
                    color.0 = if inherited {
                        Color::srgba(0.95, 0.96, 1., 0.45)
                    } else if hovered {
                        hover_color
                    } else {
                        Color::srgb(0.95, 0.96, 1.)
                    };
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
