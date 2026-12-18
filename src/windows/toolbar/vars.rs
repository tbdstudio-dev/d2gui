use bevy::picking::events::{PointerClick, PointerOut, PointerOver};
use bevy::prelude::*;
use bevy::text::FontSize;

use super::direction::ToolbarDirectionMenu;
use super::tooltip::{GlobalTooltipBubble, hide_global_tooltip};
use super::{spawn_dropdown_tool_button, spawn_text_tool_button};
use crate::canvas::{CanvasVars, D2LayoutEngine};
use crate::ui::UiRootEntity;

#[derive(Component)]
pub struct VarsSketchBtn;

#[derive(Component)]
pub struct ToolbarThemeBtn;

#[derive(Component)]
pub struct ToolbarThemeLabel;

#[derive(Component)]
pub struct ToolbarThemeMenu;

#[derive(Component)]
pub struct ToolbarEngineBtn;

#[derive(Component)]
pub struct ToolbarEngineLabel;

#[derive(Component)]
pub struct ToolbarEngineMenu;

pub fn spawn_vars_controls(row: &mut ChildSpawnerCommands) {
    spawn_text_tool_button(row, "Sketch: off", "Toggle Sketch Mode (d2-config)")
        .insert(VarsSketchBtn)
        .observe(on_sketch_btn_click);

    spawn_dropdown_tool_button(
        row,
        "Theme: 0",
        "Select Theme ID (d2-config)",
        ToolbarThemeLabel,
    )
    .insert(ToolbarThemeBtn)
    .observe(on_toggle_theme_dropdown);

    spawn_dropdown_tool_button(
        row,
        "dagre",
        "Select Layout Engine (dagre / elk)",
        ToolbarEngineLabel,
    )
    .insert(ToolbarEngineBtn)
    .observe(on_toggle_engine_dropdown);
}

pub fn init_toolbar_vars_dropdowns(mut commands: Commands, ui_root: Res<UiRootEntity>) {
    let themes: [(u32, &str); 6] = [
        (0, "0 (Neutral Default)"),
        (1, "1 (Neutral Grey)"),
        (3, "3 (Flagship Terracotta)"),
        (100, "100 (Vanilla Nitro Cola)"),
        (200, "200 (Dark Mauve)"),
        (300, "300 (Terminal)"),
    ];

    let engines = [D2LayoutEngine::Dagre, D2LayoutEngine::Elk];

    commands.entity(ui_root.0).with_children(|root| {
        // 1. Theme 下拉選單（選 0 時移除 theme-id，非 0 時寫入）
        root.spawn((
            ToolbarThemeMenu,
            Visibility::Hidden,
            ZIndex(450),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                min_width: Val::Px(170.0),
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
            for (theme_id, display_name) in themes {
                spawn_dropdown_item(menu, display_name).observe(
                    move |mut click: On<PointerClick>,
                          mut commands: Commands,
                          vars_q: Query<(Entity, &CanvasVars)>,
                          mut menu_q: Query<&mut Visibility, With<ToolbarThemeMenu>>,
                          mut label_q: Query<&mut Text, With<ToolbarThemeLabel>>| {
                        click.propagate(false);

                        let mut snapshot = vars_q
                            .single()
                            .map(|(_, v)| v.clone())
                            .unwrap_or_default();

                        if theme_id == 0 {
                            snapshot.remove_d2_config("theme-id");
                        } else {
                            snapshot.set_d2_config("theme-id", theme_id.to_string());
                        }

                        if let Ok((entity, _)) = vars_q.single() {
                            commands.entity(entity).insert(snapshot);
                        } else if !snapshot.d2_config.is_empty() || !snapshot.vars.is_empty() {
                            commands.spawn(snapshot);
                        }

                        if let Ok(mut text) = label_q.single_mut() {
                            text.0 = format!("Theme: {}", theme_id);
                        }
                        if let Ok(mut vis) = menu_q.single_mut() {
                            *vis = Visibility::Hidden;
                        }
                    },
                );
            }
        });

        // 2. Layout Engine 下拉選單
        root.spawn((
            ToolbarEngineMenu,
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
            for engine in engines {
                let label = engine.as_d2();
                spawn_dropdown_item(menu, label).observe(
                    move |mut click: On<PointerClick>,
                          mut commands: Commands,
                          vars_q: Query<(Entity, &CanvasVars)>,
                          mut menu_q: Query<&mut Visibility, With<ToolbarEngineMenu>>,
                          mut label_q: Query<&mut Text, With<ToolbarEngineLabel>>| {
                        click.propagate(false);

                        let mut snapshot = vars_q
                            .single()
                            .map(|(_, v)| v.clone())
                            .unwrap_or_default();
                        snapshot.set_d2_config("layout-engine", engine.as_d2());

                        if let Ok((entity, _)) = vars_q.single() {
                            commands.entity(entity).insert(snapshot);
                        } else {
                            commands.spawn(snapshot);
                        }

                        if let Ok(mut text) = label_q.single_mut() {
                            text.0 = engine.as_d2().to_string();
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
fn spawn_dropdown_item<'a>(menu: &'a mut ChildSpawnerCommands, label: &str) -> EntityCommands<'a> {
    let mut item = menu.spawn((
        Node {
            width: Val::Percent(100.0),
            padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
            border_radius: BorderRadius::all(Val::Px(4.0)),
            ..default()
        },
        BackgroundColor(Color::NONE),
    ));

    item.with_children(|row| {
        row.spawn((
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
    );

    item
}

fn on_sketch_btn_click(
    mut click: On<PointerClick>,
    mut commands: Commands,
    vars_q: Query<(Entity, &CanvasVars)>,
    btn_q: Query<&Children, With<VarsSketchBtn>>,
    mut text_q: Query<&mut Text>,
    mut tip_q: Query<&mut Visibility, With<GlobalTooltipBubble>>,
) {
    click.propagate(false);
    hide_global_tooltip(&mut tip_q);

    let mut snapshot = vars_q.single().map(|(_, v)| v.clone()).unwrap_or_default();

    let is_currently_on = snapshot.get_d2_config("sketch") == Some("true");
    let next_on = !is_currently_on;

    if next_on {
        snapshot.set_d2_config("sketch", "true");
    } else {
        snapshot.remove_d2_config("sketch");
    }

    let new_label = format!("Sketch: {}", if next_on { "on" } else { "off" });

    if let Ok((entity, _)) = vars_q.single() {
        commands.entity(entity).insert(snapshot);
    } else if !snapshot.d2_config.is_empty() || !snapshot.vars.is_empty() {
        commands.spawn(snapshot);
    }

    if let Ok(children) = btn_q.single() {
        for &child in children {
            if let Ok(mut text) = text_q.get_mut(child) {
                text.0 = new_label.clone();
            }
        }
    }
}

fn on_toggle_theme_dropdown(
    mut click: On<PointerClick>,
    btn_q: Query<(&UiGlobalTransform, &ComputedNode), With<ToolbarThemeBtn>>,
    mut menu_q: Query<(&mut Visibility, &mut Node), With<ToolbarThemeMenu>>,
    mut tip_q: Query<&mut Visibility, (With<GlobalTooltipBubble>, Without<ToolbarThemeMenu>)>,
    mut dir_menu_q: Query<
        &mut Visibility,
        (
            With<ToolbarDirectionMenu>,
            Without<ToolbarThemeMenu>,
            Without<GlobalTooltipBubble>,
        ),
    >,
    mut eng_menu_q: Query<
        &mut Visibility,
        (
            With<ToolbarEngineMenu>,
            Without<ToolbarThemeMenu>,
            Without<GlobalTooltipBubble>,
            Without<ToolbarDirectionMenu>,
        ),
    >,
) {
    click.propagate(false);
    if let Ok(mut vis) = tip_q.single_mut() {
        *vis = Visibility::Hidden;
    }
    if let Ok(mut vis) = dir_menu_q.single_mut() {
        *vis = Visibility::Hidden;
    }
    if let Ok(mut vis) = eng_menu_q.single_mut() {
        *vis = Visibility::Hidden;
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

fn on_toggle_engine_dropdown(
    mut click: On<PointerClick>,
    btn_q: Query<(&UiGlobalTransform, &ComputedNode), With<ToolbarEngineBtn>>,
    mut menu_q: Query<(&mut Visibility, &mut Node), With<ToolbarEngineMenu>>,
    mut tip_q: Query<&mut Visibility, (With<GlobalTooltipBubble>, Without<ToolbarEngineMenu>)>,
    mut dir_menu_q: Query<
        &mut Visibility,
        (
            With<ToolbarDirectionMenu>,
            Without<ToolbarEngineMenu>,
            Without<GlobalTooltipBubble>,
        ),
    >,
    mut theme_menu_q: Query<
        &mut Visibility,
        (
            With<ToolbarThemeMenu>,
            Without<ToolbarEngineMenu>,
            Without<GlobalTooltipBubble>,
            Without<ToolbarDirectionMenu>,
        ),
    >,
) {
    click.propagate(false);
    if let Ok(mut vis) = tip_q.single_mut() {
        *vis = Visibility::Hidden;
    }
    if let Ok(mut vis) = dir_menu_q.single_mut() {
        *vis = Visibility::Hidden;
    }
    if let Ok(mut vis) = theme_menu_q.single_mut() {
        *vis = Visibility::Hidden;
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
