use crate::canvas::shape::structured_kind;
use bevy::picking::events::{PointerClick, PointerDrag, PointerPress};
use bevy::prelude::*;
use bevy::text::FontSize;
use bevy::window::PrimaryWindow;
use vut::{
    BodyText, ButtonShape, GlassSurface, HasModifier, ThemedStyle, UiButton, VutEnvironment, Widget,
};
use vut_core::TextRole;

use super::{
    AddShapeDraft, AddShapeErrorText, AddShapeIconInput, AddShapeIconSection, AddShapeIdInput,
    AddShapeModalOverlay, AddShapeModalWindow, AddShapeNameInput, CancelAddShapeEvent,
    ConfirmAddShapeEvent, SHAPE_KINDS, ShapeKindDropdownLabel, generate_random_shape_id,
};
use crate::canvas::CanvasShape;
use crate::ime_input::spawn_ime_input;
use crate::ui::dropdown::{spawn_dropdown, spawn_dropdown_option};

pub fn spawn_add_shape_modal(
    commands: &mut Commands,
    ui_root: Entity,
    _default_name: String,
    draft: &AddShapeDraft,
) {
    let env = VutEnvironment::default();
    let current_idx = draft.shape_kind_index.min(SHAPE_KINDS.len() - 1);
    let current_label = SHAPE_KINDS[current_idx];

    commands.entity(ui_root).with_children(|root| {
        root.spawn((
            AddShapeModalOverlay,
            AddShapeModalWindow,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(460.0),
                top: Val::Px(120.0),
                width: Val::Px(340.0),
                height: Val::Auto,
                padding: UiRect::all(Val::Px(18.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                ..default()
            },
            ThemedStyle::glass(3),
            GlassSurface::frosted(3),
            ZIndex(35),
            Pickable::default(),
        ))
        .observe(|mut ev: On<PointerClick>| {
            ev.propagate(false);
        })
        .observe(|mut ev: On<PointerPress>| {
            ev.propagate(false);
        })
        .with_children(|card| {
            spawn_modal_header(card, &env);
            spawn_modal_body(card, &env, current_label);
            spawn_modal_footer(card, &env);
        });
    });

    // 初始化視窗置中座標與無空白亂數 Shape ID
    commands.queue(move |world: &mut World| {
        let random_id = {
            let mut q = world.query::<&CanvasShape>();
            generate_random_shape_id(&q.query(world))
        };

        if let Some(mut box_val) = world
            .query_filtered::<&mut crate::ime_input::ImeInputBox, With<AddShapeIdInput>>()
            .iter_mut(world)
            .next()
        {
            box_val.value = random_id.clone();
            let text_ent = box_val.text_entity;
            if let Some(mut txt) = world.get_mut::<Text>(text_ent) {
                txt.0 = random_id;
            }
        }

        let (cx, cy) = world
            .query_filtered::<&Window, With<PrimaryWindow>>()
            .iter(world)
            .next()
            .map(|w| (((w.width() - 340.0) * 0.5).max(16.0), 120.0))
            .unwrap_or((460.0, 120.0));

        if let Some(mut node) = world
            .query_filtered::<&mut Node, With<AddShapeModalWindow>>()
            .iter_mut(world)
            .next()
        {
            node.left = Val::Px(cx);
            node.top = Val::Px(cy);
        }
    });
}
fn spawn_modal_header(card: &mut ChildSpawnerCommands, env: &VutEnvironment) {
    card.spawn((
        Node {
            width: Val::Percent(100.0),
            padding: UiRect::vertical(Val::Px(2.0)),
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..default()
        },
        Pickable::default(),
    ))
    .observe(
        |mut drag: On<PointerDrag>,
         window_q: Query<&Window, With<PrimaryWindow>>,
         mut win_q: Query<(&mut Node, &ComputedNode), With<AddShapeModalWindow>>| {
            drag.propagate(false);
            let Ok((mut node, computed)) = win_q.single_mut() else {
                return;
            };
            let (max_x, max_y) = if let Ok(w) = window_q.single() {
                let inv = computed.inverse_scale_factor();
                let w_px = computed.size().x * inv;
                ((w.width() - w_px).max(0.0), (w.height() - 48.0).max(0.0))
            } else {
                (1600.0, 900.0)
            };
            if let Val::Px(x) = node.left {
                node.left = Val::Px((x + drag.delta.x).clamp(0.0, max_x));
            }
            if let Val::Px(y) = node.top {
                node.top = Val::Px((y + drag.delta.y).clamp(0.0, max_y));
            }
        },
    )
    .with_children(|header| {
        header.spawn((
            Text::new("Create New Shape"),
            TextFont {
                font_size: FontSize::Px(16.5),
                ..default()
            },
            ThemedStyle::text(TextRole::Title, vut::InkRole::OnSurface),
            Pickable::IGNORE,
        ));
        UiButton::ghost("×")
            .on_click(|cmds| cmds.trigger(CancelAddShapeEvent))
            .spawn(header, env);
    });
}

fn spawn_modal_body(card: &mut ChildSpawnerCommands, env: &VutEnvironment, current_label: &str) {
    // 1. Shape ID（預設為無空白亂數）
    BodyText::muted("Shape ID").spawn(card, env);
    let id_ent = spawn_ime_input(card, String::new());
    card.commands().entity(id_ent).insert(AddShapeIdInput);

    // 2. Shape Name / Label（選填）
    BodyText::muted("Shape Name / Label").spawn(card, env);
    let name_ent = spawn_ime_input(card, String::new());
    card.commands().entity(name_ent).insert(AddShapeNameInput);

    // 3. Shape Type（使用 vut::DropdownSelect）
    BodyText::muted("Shape Type").spawn(card, env);
    spawn_dropdown(
        card,
        env,
        structured_kind(current_label).unwrap_or(current_label),
        304.0,
        304.0,
        Some(240.0),
        ShapeKindDropdownLabel,
        |menu| {
            for (idx, &kind) in SHAPE_KINDS.iter().enumerate() {
                spawn_dropdown_option(menu, structured_kind(kind).unwrap_or(kind), move |cmds| {
                    cmds.queue(move |world: &mut World| {
                        if let Some(mut d) = world.get_resource_mut::<AddShapeDraft>() {
                            d.shape_kind_index = idx;
                        }
                        if let Some(mut txt) = world
                            .query_filtered::<&mut Text, With<ShapeKindDropdownLabel>>()
                            .iter_mut(world)
                            .next()
                        {
                            txt.0 = structured_kind(kind).unwrap_or(kind).to_string();
                        }
                        // 只有選擇 "image" 時才顯示 Icon URL 輸入框
                        if let Some(mut sec_node) = world
                            .query_filtered::<&mut Node, With<AddShapeIconSection>>()
                            .iter_mut(world)
                            .next()
                        {
                            sec_node.display = if kind == "image" {
                                Display::Flex
                            } else {
                                Display::None
                            };
                        }
                    });
                });
            }
        },
    );
    let is_image = current_label == "image";
    card.spawn((
        AddShapeIconSection,
        Node {
            display: if is_image {
                Display::Flex
            } else {
                Display::None
            },
            width: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(6.0),
            ..default()
        },
    ))
    .with_children(|sec| {
        BodyText::muted("Icon URL (Required for image)").spawn(sec, env);
        let icon_ent = spawn_ime_input(sec, String::new());
        sec.commands().entity(icon_ent).insert(AddShapeIconInput);
    });
    // 錯誤訊息提示
    card.spawn((
        AddShapeErrorText,
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(12.5),
            ..default()
        },
        TextColor(Color::srgb(0.95, 0.35, 0.35)),
        Node {
            display: Display::None,
            ..default()
        },
    ));
}

fn spawn_modal_footer(card: &mut ChildSpawnerCommands, env: &VutEnvironment) {
    card.spawn(Node {
        width: Val::Percent(100.0),
        margin: UiRect::top(Val::Px(4.0)),
        flex_direction: FlexDirection::Row,
        justify_content: JustifyContent::End,
        column_gap: Val::Px(8.0),
        ..default()
    })
    .with_children(|actions| {
        UiButton::ghost("Cancel")
            .shape(ButtonShape::Pill)
            .on_click(|cmds| cmds.trigger(CancelAddShapeEvent))
            .spawn(actions, env);

        UiButton::solid("Create")
            .shape(ButtonShape::Pill)
            .on_click(|cmds| cmds.trigger(ConfirmAddShapeEvent))
            .spawn(actions, env);
    });
}
