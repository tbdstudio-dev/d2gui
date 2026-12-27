use bevy::picking::events::{PointerClick, PointerDrag, PointerPress};
use bevy::prelude::*;
use bevy::text::FontSize;
use bevy::window::PrimaryWindow;
use vut::{BodyText, ButtonShape, GlassSurface, ThemedStyle, UiButton, VutEnvironment, Widget};
use vut_core::TextRole;

use crate::canvas::action::CanvasAction;
use crate::ime_input::{ImeInputBox, ImeInputOptions, spawn_ime_input_with_options};
use crate::windows::{BlockingModal, safe_despawn};

#[derive(Component)]
#[require(BlockingModal)]
pub struct ImportD2ModalOverlay;

#[derive(Component)]
pub struct ImportD2ModalWindow;

#[derive(Component)]
pub struct ImportD2Textarea;

#[derive(Component)]
pub struct ImportD2ErrorText;

#[derive(Event)]
pub struct ToggleImportD2Modal;

#[derive(Event)]
pub struct CancelImportD2ModalEvent;

#[derive(Event)]
pub struct ConfirmImportD2Event;

pub struct ImportD2ModalPlugin;

impl Plugin for ImportD2ModalPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_toggle_import_modal)
            .add_observer(on_cancel_import_modal)
            .add_observer(on_confirm_import)
            .add_observer(
                |ev: On<crate::keyboard::Keyboard>,
                 modal: Query<(), With<ImportD2ModalOverlay>>,
                 mut commands: Commands| {
                    if modal.is_empty() {
                        return;
                    }
                    match *ev.event() {
                        crate::keyboard::Keyboard::Cancel => {
                            commands.trigger(CancelImportD2ModalEvent)
                        }
                        crate::keyboard::Keyboard::Confirm => {
                            commands.trigger(ConfirmImportD2Event)
                        }
                        _ => {}
                    }
                },
            );
    }
}

fn on_toggle_import_modal(
    _trigger: On<ToggleImportD2Modal>,
    mut commands: Commands,
    ui_root: Res<crate::ui::UiRootEntity>,
    modal_q: Query<Entity, With<ImportD2ModalOverlay>>,
) {
    if let Ok(ent) = modal_q.single() {
        safe_despawn(&mut commands, ent);
    } else {
        spawn_import_d2_modal(&mut commands, ui_root.0);
    }
}

fn on_cancel_import_modal(
    _trigger: On<CancelImportD2ModalEvent>,
    mut commands: Commands,
    modal_q: Query<Entity, With<ImportD2ModalOverlay>>,
) {
    if let Ok(ent) = modal_q.single() {
        safe_despawn(&mut commands, ent);
    }
}

fn on_confirm_import(
    _trigger: On<ConfirmImportD2Event>,
    mut commands: Commands,
    modal_q: Query<Entity, With<ImportD2ModalOverlay>>,
    textarea_q: Query<&ImeInputBox, With<ImportD2Textarea>>,
    mut err_q: Query<(&mut Node, &mut Text), With<ImportD2ErrorText>>,
) {
    let Ok(textarea) = textarea_q.single() else {
        return;
    };
    let code = textarea.value.trim().to_string();

    // 簡單驗證：檢查 D2 程式碼是否為空，或是否包含基本的定義/連線特徵
    if code.is_empty() {
        if let Ok((mut node, mut txt)) = err_q.single_mut() {
            node.display = Display::Flex;
            txt.0 = "D2 source code cannot be empty.".to_string();
        }
        return;
    }

    let Some(graph) = crate::canvas::import::parse(&code) else {
        if let Ok((mut node, mut txt)) = err_q.single_mut() {
            node.display = Display::Flex;
            txt.0 = "No supported shapes found. Please provide shapes (e.g. id: \"Name\") or arrows (e.g. a -> b).".to_string();
        }
        return;
    };

    if let Some(error) = graph.grid_error() {
        if let Ok((mut node, mut txt)) = err_q.single_mut() {
            node.display = Display::Flex;
            txt.0 = error;
        }
        return;
    }
    // 驗證通過，執行匯入
    commands.queue(CanvasAction::Import(graph));
    if let Ok(ent) = modal_q.single() {
        safe_despawn(&mut commands, ent);
    }
}

pub fn spawn_import_d2_modal(commands: &mut Commands, ui_root: Entity) {
    let env = VutEnvironment::default();

    commands.entity(ui_root).with_children(|root| {
        root.spawn((
            ImportD2ModalOverlay,
            ImportD2ModalWindow,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(420.0),
                top: Val::Px(100.0),
                width: Val::Px(500.0),
                height: Val::Auto,
                padding: UiRect::all(Val::Px(18.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(12.0),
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
            // Header
            card.spawn((
                Node {
                    width: Val::Percent(100.0),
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
                 mut win_q: Query<(&mut Node, &ComputedNode), With<ImportD2ModalWindow>>| {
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
                    Text::new("Import D2 Source Code"),
                    TextFont {
                        font_size: FontSize::Px(16.5),
                        ..default()
                    },
                    ThemedStyle::text(TextRole::Title, vut::InkRole::OnSurface),
                    Pickable::IGNORE,
                ));
                UiButton::ghost("×")
                    .on_click(|cmds| cmds.trigger(CancelImportD2ModalEvent))
                    .spawn(header, &env);
            });

            // Body
            BodyText::muted("Paste or type your D2 source code below:").spawn(card, &env);

            let initial_placeholder = r#"id1: "Product"
id2: "Order"
id1 -> id2"#;

            let textarea_ent = spawn_ime_input_with_options(
                card,
                initial_placeholder.to_string(),
                ImeInputOptions {
                    allow_enter: true,
                    ..default()
                },
            );
            card.commands()
                .entity(textarea_ent)
                .insert(ImportD2Textarea)
                .entry::<Node>()
                .and_modify(|mut node| {
                    node.width = Val::Percent(100.0);
                    node.height = Val::Px(220.0);
                    node.min_height = Val::Px(220.0);
                    node.flex_direction = FlexDirection::Column;
                    node.align_items = AlignItems::FlexStart;
                    node.overflow = Overflow::scroll_y();
                });

            // Error text
            card.spawn((
                ImportD2ErrorText,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(12.5),
                    ..default()
                },
                TextColor(Color::srgb(0.95, 0.35, 0.35)),
                Node {
                    display: Display::None,
                    margin: UiRect::vertical(Val::Px(2.0)),
                    ..default()
                },
            ));

            // Footer
            card.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::End,
                column_gap: Val::Px(8.0),
                ..default()
            })
            .with_children(|actions| {
                UiButton::ghost("Cancel")
                    .shape(ButtonShape::Pill)
                    .on_click(|cmds| cmds.trigger(CancelImportD2ModalEvent))
                    .spawn(actions, &env);

                UiButton::solid("Import")
                    .shape(ButtonShape::Pill)
                    .on_click(|cmds| cmds.trigger(ConfirmImportD2Event))
                    .spawn(actions, &env);
            });
        });
    });

    // 修正 Footer 內的 spawn 目標與置中座標
    commands.queue(move |world: &mut World| {
        let (cx, cy) = world
            .query_filtered::<&Window, With<PrimaryWindow>>()
            .iter(world)
            .next()
            .map(|w| (((w.width() - 500.0) * 0.5).max(16.0), 100.0))
            .unwrap_or((420.0, 100.0));

        if let Some(mut node) = world
            .query_filtered::<&mut Node, With<ImportD2ModalWindow>>()
            .iter_mut(world)
            .next()
        {
            node.left = Val::Px(cx);
            node.top = Val::Px(cy);
        }
    });
}
