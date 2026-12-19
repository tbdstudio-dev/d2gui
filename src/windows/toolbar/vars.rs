use bevy::picking::events::PointerClick;
use bevy::prelude::*;
use vut::VutEnvironment;

use super::spawn_text_tool_button;
use super::tooltip::{GlobalTooltipBubble, hide_global_tooltip};
use crate::canvas::{CanvasVars, D2LayoutEngine};
use crate::ui::dropdown::{
    DropdownPortal, close_all_dropdowns, spawn_dropdown, spawn_dropdown_option,
};

#[derive(Component)]
pub struct VarsSketchBtn;

#[derive(Component)]
pub struct ToolbarThemeLabel;

#[derive(Component)]
pub struct ToolbarEngineLabel;

pub fn spawn_vars_controls(row: &mut ChildSpawnerCommands, env: &VutEnvironment) {
    spawn_text_tool_button(row, "Sketch: off", "Toggle Sketch Mode (d2-config)")
        .insert(VarsSketchBtn)
        .observe(on_sketch_btn_click);

    // 1. Theme 下拉選單（20 個選項自動支援最大高度 260px 與滾輪捲動）
    spawn_dropdown(
        row,
        env,
        "Theme: 0",
        96.0,
        220.0,
        Some(260.0),
        ToolbarThemeLabel,
        |menu| {
            for theme in crate::canvas::vars::D2_THEMES {
                let theme_id = theme.id;
                spawn_dropdown_option(menu, theme.label, move |commands| {
                    commands.queue(move |world: &mut World| {
                        let mut snapshot = world
                            .query::<&CanvasVars>()
                            .iter(world)
                            .next()
                            .cloned()
                            .unwrap_or_default();

                        if theme_id == 0 {
                            snapshot.remove_d2_config("theme-id");
                        } else {
                            snapshot.set_d2_config("theme-id", theme_id.to_string());
                        }

                        let existing = world
                            .query_filtered::<Entity, With<CanvasVars>>()
                            .iter(world)
                            .next();
                        if let Some(ent) = existing {
                            world.entity_mut(ent).insert(snapshot);
                        } else if !snapshot.d2_config.is_empty() || !snapshot.vars.is_empty() {
                            world.spawn(snapshot);
                        }

                        let mut label_q =
                            world.query_filtered::<&mut Text, With<ToolbarThemeLabel>>();
                        if let Some(mut text) = label_q.iter_mut(world).next() {
                            text.0 = format!("Theme: {}", theme_id);
                        }
                    });
                });
            }
        },
    );

    // 2. Layout Engine 下拉選單
    let engines = [
        D2LayoutEngine::Dagre,
        D2LayoutEngine::Elk,
        D2LayoutEngine::Tala,
    ];

    spawn_dropdown(
        row,
        env,
        "dagre",
        78.0,
        110.0,
        None,
        ToolbarEngineLabel,
        move |menu| {
            for engine in engines {
                spawn_dropdown_option(menu, engine.as_d2(), move |commands| {
                    commands.queue(move |world: &mut World| {
                        let mut snapshot = world
                            .query::<&CanvasVars>()
                            .iter(world)
                            .next()
                            .cloned()
                            .unwrap_or_default();
                        snapshot.set_d2_config("layout-engine", engine.as_d2());

                        let existing = world
                            .query_filtered::<Entity, With<CanvasVars>>()
                            .iter(world)
                            .next();
                        if let Some(ent) = existing {
                            world.entity_mut(ent).insert(snapshot);
                        } else {
                            world.spawn(snapshot);
                        }

                        let mut label_q =
                            world.query_filtered::<&mut Text, With<ToolbarEngineLabel>>();
                        if let Some(mut text) = label_q.iter_mut(world).next() {
                            text.0 = engine.as_d2().to_string();
                        }
                    });
                });
            }
        },
    );
}

fn on_sketch_btn_click(
    mut click: On<PointerClick>,
    mut commands: Commands,
    vars_q: Query<(Entity, &CanvasVars)>,
    btn_q: Query<&Children, With<VarsSketchBtn>>,
    mut text_q: Query<&mut Text>,
    mut tip_q: Query<&mut Visibility, With<GlobalTooltipBubble>>,
    mut portal_q: Query<(&mut Node, &DropdownPortal)>,
) {
    click.propagate(false);
    hide_global_tooltip(&mut tip_q);
    close_all_dropdowns(&mut portal_q, None);

    let mut snapshot = vars_q.single().map(|(_, v)| v.clone()).unwrap_or_default();
    let next_on = snapshot.get_d2_config("sketch") != Some("true");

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
