use bevy::picking::events::PointerDrag;
use bevy::prelude::*;
use bevy::text::FontSize;

#[derive(Component)]
pub struct CanvasBox {
    pub label: String,
}

#[derive(Resource, Default)]
pub struct BoxSpawnCounter(pub usize);

pub struct CanvasPlugin;

impl Plugin for CanvasPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<BoxSpawnCounter>()
            .add_systems(Startup, spawn_initial_boxes);
    }
}

fn spawn_initial_boxes(mut commands: Commands) {
    spawn_draggable_box(
        &mut commands,
        Vec2::new(-140.0, 20.0),
        Vec2::new(110.0, 80.0),
        Color::srgb(0.32, 0.62, 0.96),
        "Box 1",
    );
    spawn_draggable_box(
        &mut commands,
        Vec2::new(20.0, -30.0),
        Vec2::new(130.0, 90.0),
        Color::srgb(0.95, 0.48, 0.36),
        "Box 2",
    );
    spawn_draggable_box(
        &mut commands,
        Vec2::new(180.0, 50.0),
        Vec2::new(90.0, 90.0),
        Color::srgb(0.36, 0.80, 0.56),
        "Box 3",
    );
}

pub fn spawn_draggable_box(
    commands: &mut Commands,
    position: Vec2,
    size: Vec2,
    color: Color,
    label: impl Into<String>,
) -> Entity {
    let label_str = label.into();
    commands
        .spawn((
            CanvasBox {
                label: label_str.clone(),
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
                Text2d::new(label_str),
                TextFont {
                    font_size: FontSize::Px(16.0),
                    ..default()
                },
                TextColor(Color::WHITE),
                Transform::from_xyz(0.0, 0.0, 1.0),
                Pickable::IGNORE,
            ));
        })
        .observe(|drag: On<PointerDrag>, mut query: Query<&mut Transform>| {
            if let Ok(mut transform) = query.get_mut(drag.entity) {
                transform.translation.x += drag.delta.x;
                transform.translation.y -= drag.delta.y;
            }
        })
        .id()
}
