use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use std::fmt;

use super::{CanvasShape, CanvasToolMode};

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
    let triangle = Triangle2d::new(
        Vec2::new(0.0, 0.0),
        Vec2::new(-12.0, 6.0),
        Vec2::new(-12.0, -6.0),
    );
    commands.insert_resource(ArrowHeadAssets {
        mesh: meshes.add(triangle),
        material: materials.add(Color::srgb(0.88, 0.92, 0.98)),
    });
}

pub fn spawn_canvas_arrow(
    commands: &mut Commands,
    assets: &ArrowHeadAssets,
    nodes: Vec<ArrowNode>,
    label: Option<String>,
) -> Entity {
    let segment_count = nodes.len().saturating_sub(1);
    let head_entities = (0..segment_count)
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

    commands
        .spawn((CanvasArrow { nodes, label }, ArrowHeadVisual(head_entities)))
        .id()
}
pub fn update_and_draw_canvas_arrows(
    mut gizmos: Gizmos,
    mode: Res<CanvasToolMode>,
    arrows: Query<(&CanvasArrow, &ArrowHeadVisual)>,
    shapes: Query<(&Transform, &Sprite), With<CanvasShape>>,
    mut heads: Query<(&mut Transform, &mut Visibility), Without<CanvasShape>>,
    window_q: Query<&Window, With<PrimaryWindow>>,
    camera_q: Query<(&Camera, &GlobalTransform)>,
) {
    let preview_color = Color::srgb(0.40, 0.78, 1.0);
    let current_node_color = Color::srgb(1.0, 0.80, 0.20);
    let line_color = Color::srgb(0.88, 0.92, 0.98);

    // 1. 連線進行中：預覽選取外框、已串接預覽線（含自我迴圈）與滑鼠追蹤線
    if let CanvasToolMode::ConnectArrow(ref active_entities) = *mode {
        for (idx, &entity) in active_entities.iter().enumerate() {
            let Ok((tf, sprite)) = shapes.get(entity) else {
                continue;
            };
            let base_size = sprite.custom_size.unwrap_or(Vec2::new(100.0, 80.0));
            let is_last = idx + 1 == active_entities.len();

            if is_last {
                gizmos.rect_2d(
                    tf.translation.truncate(),
                    base_size + Vec2::splat(10.0),
                    current_node_color,
                );
                gizmos.rect_2d(
                    tf.translation.truncate(),
                    base_size + Vec2::splat(16.0),
                    current_node_color,
                );
            } else {
                gizmos.rect_2d(
                    tf.translation.truncate(),
                    base_size + Vec2::splat(8.0),
                    preview_color,
                );
            }
        }

        let mut self_loop_count = 0usize;
        for pair in active_entities.windows(2) {
            if pair[0] == pair[1] {
                if let Ok((tf, sp)) = shapes.get(pair[0]) {
                    draw_self_loop(&mut gizmos, tf, sp, self_loop_count, preview_color, None);
                    self_loop_count += 1;
                }
            } else {
                self_loop_count = 0;
                if let (Ok((tf_a, sp_a)), Ok((tf_b, sp_b))) =
                    (shapes.get(pair[0]), shapes.get(pair[1]))
                {
                    draw_segment(&mut gizmos, tf_a, sp_a, tf_b, sp_b, preview_color, None);
                }
            }
        }

        if let (Some(&last_entity), Ok(window), Ok((camera, cam_tf))) =
            (active_entities.last(), window_q.single(), camera_q.single())
        {
            if let (Ok((tf, sp)), Some(cursor_screen)) =
                (shapes.get(last_entity), window.cursor_position())
            {
                if let Ok(cursor_world) = camera.viewport_to_world_2d(cam_tf, cursor_screen) {
                    let pos = tf.translation.truncate();
                    let half = sp.custom_size.unwrap_or(Vec2::new(100.0, 80.0)) * 0.5;
                    let dir = cursor_world - pos;
                    if dir.length_squared() > 1.0 {
                        let start = clip_to_rect_edge(pos, dir, half);
                        gizmos.line_2d(start, cursor_world, current_node_color);
                        gizmos.circle_2d(cursor_world, 4.0, current_node_color);
                    }
                }
            }
        }
    }

    // 2. 繪製已完成的箭頭（支援一般線段與自我迴圈）
    for (arrow, head_vis) in &arrows {
        let mut self_loop_count = 0usize;
        for (pair, &head_entity) in arrow.nodes.windows(2).zip(head_vis.0.iter()) {
            let Ok((mut head_tf, mut vis)) = heads.get_mut(head_entity) else {
                continue;
            };

            if pair[0].entity == pair[1].entity {
                let Ok((tf, sp)) = shapes.get(pair[0].entity) else {
                    *vis = Visibility::Hidden;
                    continue;
                };
                draw_self_loop(
                    &mut gizmos,
                    tf,
                    sp,
                    self_loop_count,
                    line_color,
                    Some((&mut head_tf, &mut vis)),
                );
                self_loop_count += 1;
            } else {
                self_loop_count = 0;
                let (Ok((tf_a, sp_a)), Ok((tf_b, sp_b))) =
                    (shapes.get(pair[0].entity), shapes.get(pair[1].entity))
                else {
                    *vis = Visibility::Hidden;
                    continue;
                };
                draw_segment(
                    &mut gizmos,
                    tf_a,
                    sp_a,
                    tf_b,
                    sp_b,
                    line_color,
                    Some((&mut head_tf, &mut vis)),
                );
            }
        }
    }
}

fn draw_segment(
    gizmos: &mut Gizmos,
    tf_a: &Transform,
    sp_a: &Sprite,
    tf_b: &Transform,
    sp_b: &Sprite,
    color: Color,
    head_opt: Option<(&mut Transform, &mut Visibility)>,
) {
    let pos_a = tf_a.translation.truncate();
    let pos_b = tf_b.translation.truncate();
    let dir = pos_b - pos_a;
    if 1.0 > dir.length_squared() {
        if let Some((_, vis)) = head_opt {
            *vis = Visibility::Hidden;
        }
        return;
    }

    let half_a = sp_a.custom_size.unwrap_or(Vec2::new(100.0, 80.0)) * 0.5;
    let half_b = sp_b.custom_size.unwrap_or(Vec2::new(100.0, 80.0)) * 0.5;

    let start = clip_to_rect_edge(pos_a, dir, half_a);
    let end = clip_to_rect_edge(pos_b, -dir, half_b);

    if 0.0 >= (end - start).dot(dir) {
        if let Some((_, vis)) = head_opt {
            *vis = Visibility::Hidden;
        }
        return;
    }

    let unit_dir = (end - start).normalize_or_zero();
    let shaft_end = if head_opt.is_some() {
        end - unit_dir * 8.0
    } else {
        end
    };

    if (shaft_end - start).dot(unit_dir) > 0.0 {
        gizmos.line_2d(start, shaft_end, color);
    }

    if let Some((head_tf, vis)) = head_opt {
        let angle = unit_dir.y.atan2(unit_dir.x);
        head_tf.translation = end.extend(2.0);
        head_tf.rotation = Quat::from_rotation_z(angle);
        *vis = Visibility::Inherited;
    }
}

fn draw_self_loop(
    gizmos: &mut Gizmos,
    tf: &Transform,
    sp: &Sprite,
    loop_index: usize,
    color: Color,
    head_opt: Option<(&mut Transform, &mut Visibility)>,
) {
    let pos = tf.translation.truncate();
    let half = sp.custom_size.unwrap_or(Vec2::new(100.0, 80.0)) * 0.5;
    let expand = 28.0 + (loop_index as f32) * 16.0;
    let y_offset = (half.y * 0.45 - (loop_index as f32) * 12.0).max(-half.y * 0.7);
    let x_offset = (half.x * 0.35 - (loop_index as f32) * 12.0).max(-half.x * 0.7);

    let p0 = pos + Vec2::new(half.x, y_offset);
    let p1 = pos + Vec2::new(half.x + expand, y_offset);
    let p2 = pos + Vec2::new(half.x + expand, half.y + expand);
    let p3 = pos + Vec2::new(x_offset, half.y + expand);
    let end = pos + Vec2::new(x_offset, half.y);

    gizmos.line_2d(p0, p1, color);
    gizmos.line_2d(p1, p2, color);
    gizmos.line_2d(p2, p3, color);

    let shaft_end = if head_opt.is_some() {
        end + Vec2::new(0.0, 8.0)
    } else {
        end
    };
    gizmos.line_2d(p3, shaft_end, color);

    if let Some((head_tf, vis)) = head_opt {
        head_tf.translation = end.extend(2.0);
        head_tf.rotation = Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2);
        *vis = Visibility::Inherited;
    }
}

fn clip_to_rect_edge(center: Vec2, dir: Vec2, half: Vec2) -> Vec2 {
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
