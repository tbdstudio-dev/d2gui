use bevy::picking::events::PointerClick;
use bevy::prelude::*;
use vut::VutEnvironment;

use super::spawn_text_tool_button;
use super::tooltip::{GlobalTooltipBubble, hide_global_tooltip};
use crate::canvas::{D2LayoutEngine, action::CanvasAction};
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
                    commands.queue(CanvasAction::Theme(theme_id));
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
        "Engine: dagre",
        124.0,
        110.0,
        None,
        ToolbarEngineLabel,
        move |menu| {
            for engine in engines {
                spawn_dropdown_option(menu, engine.as_d2(), move |commands| {
                    commands.queue(CanvasAction::Engine(engine));
                });
            }
        },
    );
}

fn on_sketch_btn_click(
    mut click: On<PointerClick>,
    mut commands: Commands,
    mut tip_q: Query<&mut Visibility, With<GlobalTooltipBubble>>,
    mut portal_q: Query<(&mut Node, &DropdownPortal)>,
) {
    click.propagate(false);
    hide_global_tooltip(&mut tip_q);
    close_all_dropdowns(&mut portal_q, None);

    commands.queue(CanvasAction::ToggleSketch);
}
