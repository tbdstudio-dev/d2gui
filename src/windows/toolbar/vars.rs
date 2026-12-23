use bevy::picking::events::PointerClick;
use bevy::prelude::*;
use vut::VutEnvironment;

use super::tooltip::{GlobalTooltipBubble, hide_global_tooltip};
use super::{IconTrigger, spawn_icon_tool_button};
use crate::canvas::{D2LayoutEngine, action::CanvasAction};
use crate::ui::dropdown::{
    DropdownPortal, close_all_dropdowns, spawn_dropdown_option, spawn_dropdown_with_trigger,
};

#[derive(Component)]
pub struct VarsSketchBtn;

#[derive(Component)]
pub struct ToolbarThemeLabel;

#[derive(Component)]
pub struct ToolbarEngineLabel;

pub(super) fn spawn_style_controls(row: &mut ChildSpawnerCommands, env: &VutEnvironment) {
    spawn_icon_tool_button(
        row,
        env,
        icon!("pencil-ruler"),
        "Toggle Sketch Mode (d2-config)",
    )
    .insert(VarsSketchBtn)
    .observe(on_sketch_btn_click);

    // Theme 下拉選單（20 個選項自動支援最大高度 260px 與滾輪捲動）
    spawn_dropdown_with_trigger(
        row,
        env,
        IconTrigger {
            svg: icon!("palette"),
            label: "Theme: 0".into(),
            marker: ToolbarThemeLabel,
        },
        220.0,
        Some(260.0),
        |menu| {
            for theme in crate::canvas::vars::D2_THEMES {
                let theme_id = theme.id;
                spawn_dropdown_option(menu, theme.label, move |commands| {
                    commands.queue(CanvasAction::Theme(theme_id));
                });
            }
        },
    );
}

pub(super) fn spawn_engine_control(row: &mut ChildSpawnerCommands, env: &VutEnvironment) {
    let engines = [
        D2LayoutEngine::Dagre,
        D2LayoutEngine::Elk,
        D2LayoutEngine::Tala,
    ];

    spawn_dropdown_with_trigger(
        row,
        env,
        IconTrigger {
            svg: icon!("settings-2"),
            label: "Engine: Default".into(),
            marker: ToolbarEngineLabel,
        },
        110.0,
        None,
        move |menu| {
            spawn_dropdown_option(menu, "Default", |commands| {
                commands.queue(CanvasAction::Engine(None));
            });
            for engine in engines {
                spawn_dropdown_option(menu, engine.as_d2(), move |commands| {
                    commands.queue(CanvasAction::Engine(Some(engine)));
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
