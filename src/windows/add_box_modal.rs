use crate::canvas::{BoxSpawnCounter, spawn_draggable_box};
use crate::ime_input::{ImeInputBox, ImeInputText, spawn_ime_input};
use bevy::picking::events::PointerClick;
use bevy::prelude::*;
use bevy::text::FontSize;
use vut::{ButtonShape, GlassSurface, ThemedStyle, UiButton, VutEnvironment, Widget};

#[derive(Component)]
pub struct AddBoxModalOverlay;

/// 專屬標籤：標記這顆輸入框是「Add Box 彈窗」的名稱欄位
#[derive(Component)]
pub struct AddBoxNameInput;

pub fn spawn_add_box_modal(commands: &mut Commands, ui_root: Entity, default_name: String) {
    let env = VutEnvironment::default();

    commands.entity(ui_root).with_children(|root| {
        root.spawn((
            AddBoxModalOverlay,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
            ZIndex(100),
            Pickable::default(),
        ))
        .with_children(|overlay| {
            overlay
                .spawn((
                    Node {
                        width: Val::Px(340.0),
                        padding: UiRect::all(Val::Px(20.0)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(14.0),
                        border_radius: BorderRadius::all(Val::Px(12.0)),
                        ..default()
                    },
                    ThemedStyle::glass(3),
                    GlassSurface::frosted(3),
                ))
                .with_children(|card| {
                    card.spawn((
                        Text::new("Create New Box 編輯器"),
                        TextFont {
                            font_size: FontSize::Px(17.0),
                            ..default()
                        },
                        TextColor(Color::WHITE),
                    ));

                    card.spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(6.0),
                        ..default()
                    })
                    .with_children(|field| {
                        field.spawn((
                            Text::new("Box Name / Label"),
                            TextFont {
                                font_size: FontSize::Px(13.0),
                                ..default()
                            },
                            TextColor(Color::srgb(0.75, 0.78, 0.85)),
                        ));

                        let input_entity = spawn_ime_input(field, default_name);
                        field
                            .commands()
                            .entity(input_entity)
                            .insert(AddBoxNameInput);
                    });

                    card.spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::End,
                        column_gap: Val::Px(10.0),
                        margin: UiRect::top(Val::Px(4.0)),
                        ..default()
                    })
                    .with_children(|actions| {
                        let cancel_btn = UiButton::ghost("Cancel")
                            .shape(ButtonShape::Pill)
                            .spawn(actions, &env);

                        actions.commands().entity(cancel_btn).observe(
                            |_click: On<PointerClick>,
                             mut commands: Commands,
                             modal_q: Query<Entity, With<AddBoxModalOverlay>>| {
                                for e in &modal_q {
                                    commands.entity(e).despawn();
                                }
                            },
                        );

                        let create_btn = UiButton::solid("Create")
                            .shape(ButtonShape::Pill)
                            .spawn(actions, &env);

                        actions.commands().entity(create_btn).observe(
                            |_click: On<PointerClick>,
                             mut commands: Commands,
                             mut counter: ResMut<BoxSpawnCounter>,
                             modal_q: Query<Entity, With<AddBoxModalOverlay>>,
                             modal_input_q: Query<&ImeInputBox, With<AddBoxNameInput>>| {
                                let box_label = modal_input_q
                                    .iter()
                                    .next()
                                    .map(|b| b.value.clone())
                                    .unwrap_or_else(|| "Box".to_string());

                                let idx = counter.0;
                                counter.0 += 1;
                                let offset = (idx % 6) as f32 * 28.0 - 60.0;
                                let palette = [
                                    Color::srgb(0.32, 0.62, 0.96),
                                    Color::srgb(0.95, 0.48, 0.36),
                                    Color::srgb(0.36, 0.80, 0.56),
                                    Color::srgb(0.85, 0.55, 0.95),
                                ];
                                let color = palette[idx % palette.len()];

                                spawn_draggable_box(
                                    &mut commands,
                                    Vec2::new(offset, -offset * 0.6),
                                    Vec2::new(110.0, 80.0),
                                    color,
                                    box_label,
                                );

                                for e in &modal_q {
                                    commands.entity(e).despawn();
                                }
                            },
                        );
                    });
                });
        });
    });
}
