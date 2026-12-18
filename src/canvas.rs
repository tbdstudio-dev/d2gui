use bevy::picking::events::{PointerClick, PointerDrag};
use bevy::prelude::*;
use bevy::text::FontSize;
use std::fmt;

#[derive(Resource, Default, PartialEq, Eq, Debug, Clone)]
pub enum CanvasToolMode {
    #[default]
    SelectAndDrag,
    /// 正在建立連線：Option<Entity> 記錄已經選取的第一個起點 Shape
    ConnectArrow(Option<Entity>),
}

#[derive(Component, Clone, Debug)]
pub struct CanvasShape {
    pub id: String,    // 唯一識別碼，例如 "shape_1"
    pub label: String, // 顯示文字，例如 "User Service"
    pub kind: String,  // D2 形狀類型，例如 "rectangle", "circle"
}

impl fmt::Display for CanvasShape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let escaped_label = self.label.replace('"', "\\\"");
        if self.kind.is_empty() || self.kind == "rectangle" {
            write!(f, "{}: \"{}\"", self.id, escaped_label)
        } else {
            write!(
                f,
                "{}: \"{}\" {{ shape: {} }}",
                self.id, escaped_label, self.kind
            )
        }
    }
}

#[derive(Clone, Debug)]
pub struct ArrowNode {
    pub entity: Entity,   // 方便在畫布上查詢該圖形的 Transform 座標畫線
    pub shape_id: String, // 方便直接組裝 D2 語法（例如 "shape_1"）
}

#[derive(Component, Clone, Debug)]
pub struct CanvasArrow {
    /// 支援兩個端點 (A -> B) 或連續多個端點 (A -> B -> C)
    pub nodes: Vec<ArrowNode>,
    /// 箭頭線上的選填文字標籤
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

#[derive(Resource, Default)]
pub struct ShapeSpawnCounter(pub usize);

pub struct CanvasPlugin;

impl Plugin for CanvasPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ShapeSpawnCounter>()
            .init_resource::<CanvasToolMode>()
            .add_systems(Startup, spawn_initial_shapes)
            .add_systems(Update, draw_canvas_arrows);
    }
}

fn spawn_initial_shapes(mut commands: Commands) {
    spawn_draggable_shape(
        &mut commands,
        Vec2::new(-140.0, 20.0),
        Vec2::new(110.0, 80.0),
        Color::srgb(0.32, 0.62, 0.96),
        "id3",
        "Shape 1",
        "rectangle",
    );
    spawn_draggable_shape(
        &mut commands,
        Vec2::new(20.0, -30.0),
        Vec2::new(130.0, 90.0),
        Color::srgb(0.95, 0.48, 0.36),
        "id2",
        "Shape 2",
        "rectangle",
    );
    spawn_draggable_shape(
        &mut commands,
        Vec2::new(180.0, 50.0),
        Vec2::new(90.0, 90.0),
        Color::srgb(0.36, 0.80, 0.56),
        "id1",
        "Shape 3",
        "rectangle",
    );
}
pub fn spawn_draggable_shape(
    commands: &mut Commands,
    position: Vec2,
    size: Vec2,
    color: Color,
    id: &str,
    label: &str,
    kind: &str,
) -> Entity {
    commands
        .spawn((
            CanvasShape {
                id: id.into(),
                label: label.into(),
                kind: kind.into(),
            },
            Sprite {
                color,
                custom_size: Some(size),
                ..default()
            },
            Transform::from_xyz(position.x, position.y, 0.0),
            Pickable::default(),
        ))
        .with_children(|parent| {
            parent.spawn((
                Text2d::new(label),
                TextFont {
                    font_size: FontSize::Px(16.0),
                    ..default()
                },
                TextColor(Color::WHITE),
                Transform::from_xyz(0.0, 0.0, 1.0),
                Pickable::IGNORE,
            ));
        })
        .observe(on_shape_drag)
        .observe(on_shape_click_for_connect)
        .id()
}

fn on_shape_drag(
    drag: On<PointerDrag>,
    mode: Res<CanvasToolMode>,
    mut query: Query<&mut Transform>,
) {
    if *mode != CanvasToolMode::SelectAndDrag {
        return;
    }
    if let Ok(mut transform) = query.get_mut(drag.entity) {
        transform.translation.x += drag.delta.x;
        transform.translation.y -= drag.delta.y;
    }
}

fn on_shape_click_for_connect(
    mut click: On<PointerClick>,
    mut commands: Commands,
    mut mode: ResMut<CanvasToolMode>,
    shape_q: Query<&CanvasShape>,
) {
    let CanvasToolMode::ConnectArrow(start_opt) = *mode else {
        return;
    };
    click.propagate(false);

    match start_opt {
        None => {
            *mode = CanvasToolMode::ConnectArrow(Some(click.entity));
        }
        Some(start_entity) => {
            if start_entity == click.entity {
                *mode = CanvasToolMode::ConnectArrow(None);
                return;
            }

            if let (Ok(start_shape), Ok(end_shape)) =
                (shape_q.get(start_entity), shape_q.get(click.entity))
            {
                commands.spawn(CanvasArrow {
                    nodes: vec![
                        ArrowNode {
                            entity: start_entity,
                            shape_id: start_shape.id.clone(),
                        },
                        ArrowNode {
                            entity: click.entity,
                            shape_id: end_shape.id.clone(),
                        },
                    ],
                    label: None,
                });
            }

            *mode = CanvasToolMode::SelectAndDrag;
        }
    }
}

fn draw_canvas_arrows(
    mut gizmos: Gizmos,
    mode: Res<CanvasToolMode>,
    arrows: Query<&CanvasArrow>,
    shapes: Query<(&Transform, &Sprite), With<CanvasShape>>,
) {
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

    for arrow in &arrows {
        for pair in arrow.nodes.windows(2) {
            let (Ok((tf_a, sp_a)), Ok((tf_b, sp_b))) =
                (shapes.get(pair[0].entity), shapes.get(pair[1].entity))
            else {
                continue;
            };

            let pos_a = tf_a.translation.truncate();
            let pos_b = tf_b.translation.truncate();
            let dir = pos_b - pos_a;
            if dir.length_squared() < 1.0 {
                continue;
            }

            let half_a = sp_a.custom_size.unwrap_or(Vec2::new(100.0, 80.0)) * 0.5;
            let half_b = sp_b.custom_size.unwrap_or(Vec2::new(100.0, 80.0)) * 0.5;

            let start = clip_to_rect_edge(pos_a, dir, half_a);
            let end = clip_to_rect_edge(pos_b, -dir, half_b);

            gizmos.arrow_2d(start, end, Color::srgb(0.88, 0.92, 0.98));
        }
    }
}

fn clip_to_rect_edge(center: Vec2, dir: Vec2, half_extents: Vec2) -> Vec2 {
    let tx = if dir.x.abs() > 1e-4 {
        half_extents.x / dir.x.abs()
    } else {
        f32::MAX
    };
    let ty = if dir.y.abs() > 1e-4 {
        half_extents.y / dir.y.abs()
    } else {
        f32::MAX
    };
    let t = tx.min(ty);
    center + dir * t
}
