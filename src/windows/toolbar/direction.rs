use bevy::picking::events::{PointerClick, PointerOut, PointerOver};
use bevy::prelude::*;
use bevy::text::FontSize;

use super::spawn_dropdown_tool_button;
use super::tooltip::GlobalTooltipBubble;
use crate::canvas::{CanvasDirection, D2Direction};
use crate::ui::UiRootEntity;

#[derive(Component)]
pub struct ToolbarDirectionBtn;

#[derive(Component)]
pub struct ToolbarDirectionLabel;

#[derive(Component)]
pub struct ToolbarDirectionMenu;

pub fn spawn_direction_control(row: &mut ChildSpawnerCommands) {
    spawn_dropdown_tool_button(row, "down", "Layout Direction", ToolbarDirectionLabel)
        .insert(ToolbarDirectionBtn)
        .observe(on_toggle_direction_dropdown);
}

pub fn init_toolbar_direction_dropdown(mut commands: Commands, ui_root: Res<UiRootEntity>) {
    let directions = [
        D2Direction::Down,
        D2Direction::Right,
        D2Direction::Up,
        D2Direction::Left,
    ];

    commands.entity(ui_root.0).with_children(|root| {
        root.spawn((
            ToolbarDirectionMenu,
            Visibility::Hidden,
            ZIndex(450),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                min_width: Val::Px(110.0),
                padding: UiRect::all(Val::Px(4.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.2)),
            BackgroundColor(Color::srgb(0.11, 0.13, 0.16)),
        ))
        .with_children(|menu| {
            for dir in directions {
                let label = dir.as_d2();
                menu.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                        border_radius: BorderRadius::all(Val::Px(4.0)),
                        ..default()
                    },
                    BackgroundColor(Color::NONE),
                ))
                .with_children(|item| {
                    item.spawn((
                        Text::new(label),
                        TextFont {
                            font_size: FontSize::Px(13.0),
                            ..default()
                        },
                        TextColor(Color::WHITE),
                        Pickable::IGNORE,
                    ));
                })
                .observe(

                    |mut over: On<PointerOver>, mut bg_q: Query<&mut BackgroundColor>| {
                        if let Ok(mut bg) = bg_q.get_mut(over.entity) {
                            bg.0 = Color::srgba(1.0, 1.0, 1.0, 0.10);
                        }
                        over.propagate(false);
                    },
                )
                .observe(

                    |mut out: On<PointerOut>, mut bg_q: Query<&mut BackgroundColor>| {
                        if let Ok(mut bg) = bg_q.get_mut(out.entity) {
                            bg.0 = Color::NONE;
                        }
                        out.propagate(false);
                    },
                )
                .observe(
                    move |mut click: On<PointerClick>,
                          mut commands: Commands,
                          dir_q: Query<(Entity, &CanvasDirection)>,
                          mut menu_q: Query<&mut Visibility, With<ToolbarDirectionMenu>>,
                          mut label_q: Query<&mut Text, With<ToolbarDirectionLabel>>| {
                        click.propagate(false);

                        if let Ok((entity, _)) = dir_q.single() {
                            commands
                                .entity(entity)
                                .insert(CanvasDirection { direction: dir });
                        } else {
                            commands.spawn(CanvasDirection { direction: dir });
                        }

                        if let Ok(mut text) = label_q.single_mut() {
                            text.0 = dir.as_d2().to_string();
                        }
                        if let Ok(mut vis) = menu_q.single_mut() {
                            *vis = Visibility::Hidden;
                        }
                    },
                );
            }
        });
    });
}

fn on_toggle_direction_dropdown(
    mut click: On<PointerClick>,
    btn_q: Query<(&UiGlobalTransform, &ComputedNode), With<ToolbarDirectionBtn>>,
    mut menu_q: Query<(&mut Visibility, &mut Node), With<ToolbarDirectionMenu>>,
    mut tip_q: Query<&mut Visibility, (With<GlobalTooltipBubble>, Without<ToolbarDirectionMenu>)>,
) {
    click.propagate(false);
    if let Ok(mut tip_vis) = tip_q.single_mut() {
        *tip_vis = Visibility::Hidden;
    }

    if let (Ok((transform, computed)), Ok((mut vis, mut node))) =
        (btn_q.single(), menu_q.single_mut())
    {
        if *vis == Visibility::Hidden {
            let inv_scale = computed.inverse_scale_factor();
            let center = transform.translation * inv_scale;
            let half_size = computed.size() * inv_scale * 0.5;

            node.left = Val::Px((center.x - half_size.x - 14.0).max(0.0));
            node.top = Val::Px(center.y + half_size.y - 14.0 + 6.0);
            *vis = Visibility::Inherited;
        } else {
            *vis = Visibility::Hidden;
        }
    }
}
