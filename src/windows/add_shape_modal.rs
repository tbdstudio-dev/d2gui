use crate::canvas::{DEFAULT_SHAPE_SIZE, ShapeSpawnCounter, spawn_draggable_shape};
use crate::ime_input::{ImeInputBox, spawn_ime_input};
use crate::windows::safe_despawn;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::picking::events::PointerClick;
use bevy::prelude::*;
use bevy::text::FontSize;
use vut::{ButtonShape, GlassSurface, ThemedStyle, UiButton, VutEnvironment, Widget};
use vut_core::TextRole;

#[derive(Component)]
pub struct AddShapeModalOverlay;

#[derive(Component)]
pub struct AddShapeNameInput;

#[derive(Component)]
pub struct AddShapeIdInput;

#[derive(Component)]
pub struct ShapeKindDropdownMenu;

#[derive(Component)]
pub struct ShapeKindDropdownLabel;

#[derive(Component, Clone, Copy)]
pub struct ShapeOptionItem(pub usize);

#[derive(Resource, Clone, Debug)]
pub struct AddShapeDraft {
    pub shape_kind_index: usize,
    pub default_size: Vec2,
    pub color_index: usize,
}

impl Default for AddShapeDraft {
    fn default() -> Self {
        Self {
            shape_kind_index: 0,
            default_size: DEFAULT_SHAPE_SIZE,
            color_index: 0,
        }
    }
}

const SHAPE_OPTIONS: &[(&str, &str)] = &[
    ("rectangle", "Rectangle"),
    ("circle", "Circle"),
    ("cylinder", "Cylinder (DB)"),
    ("diamond", "Diamond"),
    ("cloud", "Cloud"),
    ("person", "Person"),
];
pub fn spawn_add_shape_modal(
    commands: &mut Commands,
    ui_root: Entity,
    default_name: String,
    draft: &AddShapeDraft,
) {
    let env = VutEnvironment::default();
    let current_idx = draft.shape_kind_index.min(SHAPE_OPTIONS.len() - 1);
    let current_label = SHAPE_OPTIONS[current_idx].1;

    commands.entity(ui_root).with_children(|root| {
        root.spawn((
            AddShapeModalOverlay,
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
                        overflow: Overflow::visible(),
                        ..default()
                    },
                    ThemedStyle::glass(3),
                    GlassSurface::frosted(3),
                ))
                .with_children(|card| {
                    card.spawn((
                        Text::new("Create New Shape"),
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
                            Text::new("Shape ID"),
                            TextFont {
                                font_size: FontSize::Px(13.0),
                                ..default()
                            },
                            TextColor(Color::srgb(0.75, 0.78, 0.85)),
                        ));

                        let input_entity = spawn_ime_input(field, default_name.clone());
                        field
                            .commands()
                            .entity(input_entity)
                            .insert(AddShapeIdInput);
                    });
                    // 1. 名稱輸入欄位
                    card.spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(6.0),
                        ..default()
                    })
                    .with_children(|field| {
                        field.spawn((
                            Text::new("Shape Name / Label"),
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
                            .insert(AddShapeNameInput);
                    });

                    // 2. 下拉選單欄位
                    card.spawn((
                        Node {
                            position_type: PositionType::Relative,
                            width: Val::Percent(100.0),
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(6.0),
                            overflow: Overflow::visible(),
                            ..default()
                        },
                        ZIndex(200),
                    ))
                    .with_children(|field| {
                        field.spawn((
                            Text::new("Shape Type"),
                            TextFont {
                                font_size: FontSize::Px(13.0),
                                ..default()
                            },
                            TextColor(Color::srgb(0.75, 0.78, 0.85)),
                        ));

                        field
                            .spawn((
                                Node {
                                    width: Val::Percent(100.0),
                                    min_height: Val::Px(38.0),
                                    padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)),
                                    border: UiRect::all(Val::Px(1.0)),
                                    border_radius: BorderRadius::all(Val::Px(6.0)),
                                    justify_content: JustifyContent::SpaceBetween,
                                    align_items: AlignItems::Center,
                                    ..default()
                                },
                                BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.18)),
                                BackgroundColor(Color::srgb(0.14, 0.16, 0.20)),
                            ))
                            .with_children(|trig| {
                                trig.spawn((
                                    ShapeKindDropdownLabel,
                                    Text::new(current_label),
                                    TextFont {
                                        font_size: FontSize::Px(14.0),
                                        ..default()
                                    },
                                    ThemedStyle::text(TextRole::Body, vut::InkRole::OnSurface),
                                    Pickable::IGNORE,
                                ));
                                trig.spawn((
                                    Text::new("▼"),
                                    TextFont {
                                        font_size: FontSize::Px(11.0),
                                        ..default()
                                    },
                                    TextColor(Color::srgb(0.65, 0.70, 0.78)),
                                    Pickable::IGNORE,
                                ));
                            })
                            .observe(on_toggle_dropdown);

                        field
                            .spawn((
                                ShapeKindDropdownMenu,
                                Visibility::Hidden,
                                ZIndex(300),
                                Node {
                                    position_type: PositionType::Absolute,
                                    top: Val::Px(66.0),
                                    left: Val::Px(0.0),
                                    right: Val::Px(0.0),
                                    max_height: Val::Px(220.0),
                                    padding: UiRect::all(Val::Px(4.0)),
                                    flex_direction: FlexDirection::Column,
                                    row_gap: Val::Px(2.0),
                                    border: UiRect::all(Val::Px(1.0)),
                                    border_radius: BorderRadius::all(Val::Px(6.0)),
                                    overflow: Overflow::scroll_y(),
                                    ..default()
                                },
                                BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.2)),
                                BackgroundColor(Color::srgb(0.11, 0.13, 0.16)),
                            ))
                            .with_children(|list| {
                                spawn_dropdown_items(list, current_idx);
                            });
                    });

                    // 3. 底部按鈕列
                    card.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            flex_direction: FlexDirection::Row,
                            justify_content: JustifyContent::End,
                            column_gap: Val::Px(10.0),
                            margin: UiRect::top(Val::Px(4.0)),
                            ..default()
                        },
                        ZIndex(1),
                    ))
                    .with_children(|actions| {
                        let cancel_btn = UiButton::ghost("Cancel")
                            .shape(ButtonShape::Pill)
                            .spawn(actions, &env);

                        actions
                            .commands()
                            .entity(cancel_btn)
                            .observe(on_cancel_modal);

                        let create_btn = UiButton::solid("Create")
                            .shape(ButtonShape::Pill)
                            .spawn(actions, &env);

                        actions
                            .commands()
                            .entity(create_btn)
                            .observe(on_create_shape);
                    });
                });
        });
    });
}
fn spawn_dropdown_items(list: &mut ChildSpawnerCommands, current_idx: usize) {
    for (idx, &(_val, label)) in SHAPE_OPTIONS.iter().enumerate() {
        let is_selected = idx == current_idx;
        list.spawn((
            ShapeOptionItem(idx),
            Node {
                width: Val::Percent(100.0),
                padding: UiRect::axes(Val::Px(10.0), Val::Px(7.0)),
                border_radius: BorderRadius::all(Val::Px(4.0)),
                ..default()
            },
            BackgroundColor(if is_selected {
                Color::srgba(0.22, 0.52, 0.88, 0.35)
            } else {
                Color::NONE
            }),
        ))
        .with_children(|item| {
            item.spawn((
                Text::new(label),
                TextFont {
                    font_size: FontSize::Px(13.5),
                    ..default()
                },
                TextColor(if is_selected {
                    Color::srgb(0.45, 0.78, 1.0)
                } else {
                    Color::WHITE
                }),
                Pickable::IGNORE,
            ));
        })
        .observe(on_select_option_item)
        .observe(on_hover_option_item)
        .observe(on_unhover_option_item);
    }
}

fn on_hover_option_item(
    hover: On<PointerOver>,
    draft: Res<AddShapeDraft>,
    mut item_q: Query<(&ShapeOptionItem, &mut BackgroundColor)>,
) {
    if let Ok((item, mut bg)) = item_q.get_mut(hover.entity) {
        if item.0 != draft.shape_kind_index {
            bg.0 = Color::srgba(1.0, 1.0, 1.0, 0.10);
        }
    }
}

fn on_unhover_option_item(
    unhover: On<PointerOut>,
    draft: Res<AddShapeDraft>,
    mut item_q: Query<(&ShapeOptionItem, &mut BackgroundColor)>,
) {
    if let Ok((item, mut bg)) = item_q.get_mut(unhover.entity) {
        if item.0 != draft.shape_kind_index {
            bg.0 = Color::NONE;
        }
    }
}

pub fn scroll_add_shape_select(
    mut wheel_events: MessageReader<MouseWheel>,
    mut menu_q: Query<
        (&Visibility, &mut ScrollPosition, &ComputedNode),
        With<ShapeKindDropdownMenu>,
    >,
) {
    let mut delta_y = 0.0;
    for ev in wheel_events.read() {
        let dy = match ev.unit {
            MouseScrollUnit::Line => ev.y * 28.0,
            MouseScrollUnit::Pixel => ev.y,
        };
        delta_y -= dy;
    }

    if delta_y == 0.0 {
        return;
    }

    for (vis, mut scroll, computed) in &mut menu_q {
        if *vis == Visibility::Hidden {
            continue;
        }
        let max_scroll = (computed.content_size().y - computed.size().y).max(0.0);
        scroll.y = (scroll.y + delta_y).clamp(0.0, max_scroll);
    }
}

fn on_toggle_dropdown(
    mut click: On<PointerClick>,
    mut menu_q: Query<&mut Visibility, With<ShapeKindDropdownMenu>>,
) {
    click.propagate(false);
    if let Ok(mut vis) = menu_q.single_mut() {
        *vis = match *vis {
            Visibility::Hidden => Visibility::Inherited,
            _ => Visibility::Hidden,
        };
    }
}

fn on_select_option_item(
    mut click: On<PointerClick>,
    mut draft: ResMut<AddShapeDraft>,
    mut label_q: Query<&mut Text, With<ShapeKindDropdownLabel>>,
    mut menu_q: Query<&mut Visibility, With<ShapeKindDropdownMenu>>,
    mut all_items_q: Query<(Entity, &ShapeOptionItem, &mut BackgroundColor, &Children)>,
    mut text_color_q: Query<&mut TextColor>,
) {
    click.propagate(false);
    let Ok((_, clicked_item, _, _)) = all_items_q.get(click.entity) else {
        return;
    };

    let idx = clicked_item.0.min(SHAPE_OPTIONS.len() - 1);
    draft.shape_kind_index = idx;

    // 1. 更新主按鈕顯示文字
    if let Ok(mut text) = label_q.single_mut() {
        text.0 = SHAPE_OPTIONS[idx].1.to_string();
    }

    // 2. 同步更新選單內所有選項的藍色高亮狀態（這樣不用關閉彈窗、直接重開選單也會看到正確位置）
    for (_entity, item, mut bg, children) in &mut all_items_q {
        let is_sel = item.0 == idx;
        bg.0 = if is_sel {
            Color::srgba(0.22, 0.52, 0.88, 0.35)
        } else {
            Color::NONE
        };
        for child in children.iter() {
            if let Ok(mut tc) = text_color_q.get_mut(child) {
                tc.0 = if is_sel {
                    Color::srgb(0.45, 0.78, 1.0)
                } else {
                    Color::WHITE
                };
            }
        }
    }

    // 3. 收合下拉選單
    if let Ok(mut vis) = menu_q.single_mut() {
        *vis = Visibility::Hidden;
    }
}

fn on_cancel_modal(
    _click: On<PointerClick>,
    mut commands: Commands,
    modal_q: Query<Entity, With<AddShapeModalOverlay>>,
) {
    for e in &modal_q {
        commands.entity(e).despawn();
    }
}

fn on_create_shape(
    _click: On<PointerClick>,
    mut commands: Commands,
    mut counter: ResMut<ShapeSpawnCounter>,
    mut draft: ResMut<AddShapeDraft>,
    modal_q: Query<Entity, With<AddShapeModalOverlay>>,
    modal_input_q: Query<&ImeInputBox, With<AddShapeNameInput>>,
    modal_id_input_q: Query<&ImeInputBox, With<AddShapeIdInput>>,
) {
    let shape_id = modal_id_input_q
        .iter()
        .next()
        .map(|b| b.value.clone())
        .unwrap_or_else(|| "Shape".to_string());
    let shape_label = modal_input_q
        .iter()
        .next()
        .map(|b| b.value.clone())
        .unwrap_or_else(|| "Shape".to_string());

    let current_idx = draft.shape_kind_index.min(SHAPE_OPTIONS.len() - 1);
    let shape_kind = SHAPE_OPTIONS[current_idx].0.to_string();

    let idx = counter.0;
    counter.0 += 1;
    draft.color_index = idx % 4;

    let offset = (idx % 6) as f32 * 28.0 - 60.0;
    let palette = [
        Color::srgb(0.32, 0.62, 0.96),
        Color::srgb(0.95, 0.48, 0.36),
        Color::srgb(0.36, 0.80, 0.56),
        Color::srgb(0.85, 0.55, 0.95),
    ];
    let color = palette[draft.color_index];

    spawn_draggable_shape(
        &mut commands,
        Vec2::new(offset, -offset * 0.6),
        draft.default_size,
        color,
        &shape_id,
        &shape_label,
        &shape_kind,
    );

    for e in &modal_q {
        commands.entity(e).despawn();
    }
}
