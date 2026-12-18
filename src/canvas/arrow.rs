use bevy::prelude::*;
use std::fmt;

use super::{CanvasShape, CanvasToolMode};

#[derive(Clone, Debug)]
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
            Some(text) if !text.is_empty() => {
                let escaped = text.replace('"', "\\\"");
                write!(f, "{}: \"{}\"", chain, escaped)
            }
            _ => write!(f, "{}", chain),
        }
    }
}

/// 全場共用的實心三角形箭頭資源
#[derive(Resource)]
pub struct ArrowHeadAssets {
    pub mesh: Handle<Mesh>,
    pub material: Handle<ColorMaterial>,
}

/// 掛載於 CanvasArrow 實體上，記錄對應的實心三角形頭實體
#[derive(Component)]
pub struct ArrowHeadVisual(pub Entity);

pub fn setup_arrow_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut gizmo_config: ResMut<GizmoConfigStore>,
) {
    let (config, _) = gizmo_config.config_mut::<DefaultGizmoConfigGroup>();
    config.line.width = 2.5;

    let triangle = Triangle2d::new(
        Vec2::new(0.0, 0.0),
        Vec2::new(-12.0, 5.0),
        Vec2::new(-12.0, -5.0),
    );
    commands.insert_resource(ArrowHeadAssets {
        mesh: meshes.add(triangle),
        material: materials.add(ColorMaterial::from(Color::srgb(0.88, 0.92, 0.98))),
    });
}

/// 建立 CanvasArrow 並自動生成固定尺寸的實心三角形箭頭
pub fn spawn_canvas_arrow(
    commands: &mut Commands,
    assets: &ArrowHeadAssets,
    nodes: Vec<ArrowNode>,
    label: Option<String>,
) -> Entity {
    let head_entity = commands
        .spawn((
            Mesh2d(assets.mesh.clone()),
            MeshMaterial2d(assets.material.clone()),
            Transform::from_xyz(0.0, 0.0, 2.0),
            Visibility::Hidden,
        ))
        .id();

    commands
        .spawn((CanvasArrow { nodes, label }, ArrowHeadVisual(head_entity)))
        .id()
}
pub fn update_and_draw_canvas_arrows(
    mut gizmos: Gizmos,
    mode: Res<CanvasToolMode>,
    arrows: Query<(&CanvasArrow, &ArrowHeadVisual)>,
    shapes: Query<(&Transform, &Sprite), With<CanvasShape>>,
    mut heads: Query<(&mut Transform, &mut Visibility), Without<CanvasShape>>,
) {
    // 1. 選取起點時的亮藍色外框提示
    if let CanvasToolMode::ConnectArrow(Some(start_entity)) = *mode {
        if let Ok((tf, sprite)) = shapes.get(start_entity) {
            let size = sprite.custom_size.unwrap_or(Vec2::new(100.0, 80.0)) + Vec2::splat(10.0);
            gizmos.rect_2d(
                tf.translation.truncate(),
                size,
                Color::srgb(0.40, 0.78, 1.0),
            );
        }
    }

    let line_color = Color::srgb(0.88, 0.92, 0.98);

    // 2. 繪製線身並對齊固定大小的實心三角形箭頭
    for (arrow, head_vis) in &arrows {
        let Ok((mut head_tf, mut vis)) = heads.get_mut(head_vis.0) else {
            continue;
        };

        let Some(pair) = arrow.nodes.windows(2).last() else {
            *vis = Visibility::Hidden;
            continue;
        };

        let (Ok((tf_a, sp_a)), Ok((tf_b, sp_b))) =
            (shapes.get(pair[0].entity), shapes.get(pair[1].entity))
        else {
            *vis = Visibility::Hidden;
            continue;
        };

        let pos_a = tf_a.translation.truncate();
        let pos_b = tf_b.translation.truncate();
        let dir = pos_b - pos_a;
        if dir.length_squared() < 1.0 {
            *vis = Visibility::Hidden;
            continue;
        }

        let half_a = sp_a.custom_size.unwrap_or(Vec2::new(100.0, 80.0)) * 0.5;
        let half_b = sp_b.custom_size.unwrap_or(Vec2::new(100.0, 80.0)) * 0.5;

        let start = clip_to_rect_edge(pos_a, dir, half_a);
        let end = clip_to_rect_edge(pos_b, -dir, half_b);

        if (end - start).dot(dir) <= 0.0 {
            *vis = Visibility::Hidden;
            continue;
        }

        let unit_dir = (end - start).normalize_or_zero();
        let shaft_end = end - unit_dir * 8.0;
        if (shaft_end - start).dot(unit_dir) > 0.0 {
            gizmos.line_2d(start, shaft_end, line_color);
        }

        let angle = unit_dir.y.atan2(unit_dir.x);
        head_tf.translation = end.extend(2.0);
        head_tf.rotation = Quat::from_rotation_z(angle);
        *vis = Visibility::Inherited;
    }
}

fn clip_to_rect_edge(center: Vec2, dir: Vec2, half_extents: Vec2) -> Vec2 {
    let unit_dir = dir.normalize_or_zero();
    if unit_dir == Vec2::ZERO {
        return center;
    }

    let tx = if unit_dir.x.abs() > 1e-4 {
        half_extents.x / unit_dir.x.abs()
    } else {
        f32::MAX
    };
    let ty = if unit_dir.y.abs() > 1e-4 {
        half_extents.y / unit_dir.y.abs()
    } else {
        f32::MAX
    };

    center + unit_dir * tx.min(ty)
}
