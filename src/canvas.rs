pub mod arrow;

pub use arrow::{ArrowNode, CanvasArrow};

use arrow::{
    ArrowHeadAssets, setup_arrow_assets, spawn_canvas_arrow, update_and_draw_canvas_arrows,
};
use bevy::picking::events::{PointerClick, PointerDrag};
use bevy::prelude::*;
use bevy::text::FontSize;
use std::fmt;

#[derive(Resource, Default, PartialEq, Eq, Debug, Clone)]
pub enum CanvasToolMode {
    #[default]
    SelectAndDrag,
    ConnectArrow(Option<Entity>),
}

#[derive(Component, Clone, Debug)]
pub struct CanvasShape {
    pub id: String,
    pub label: String,
    pub kind: String,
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

#[derive(Resource, Default)]
pub struct ShapeSpawnCounter(pub usize);

pub struct CanvasPlugin;

impl Plugin for CanvasPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ShapeSpawnCounter>()
            .init_resource::<CanvasToolMode>()
            .add_systems(Startup, (setup_arrow_assets, spawn_initial_shapes))
            .add_systems(Update, update_and_draw_canvas_arrows);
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
    arrow_assets: Res<ArrowHeadAssets>,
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
                spawn_canvas_arrow(
                    &mut commands,
                    &arrow_assets,
                    vec![
                        ArrowNode {
                            entity: start_entity,
                            shape_id: start_shape.id.clone(),
                        },
                        ArrowNode {
                            entity: click.entity,
                            shape_id: end_shape.id.clone(),
                        },
                    ],
                    None,
                );
            }

            *mode = CanvasToolMode::SelectAndDrag;
        }
    }
}
