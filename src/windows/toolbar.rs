use bevy::picking::events::PointerClick;
use bevy::prelude::*;
use vut::{
    BodyText, ButtonShape, Column, HasModifier, Row, UiButton, VutEnvironment, Widget,
    docking::window::SubWindow, vut,
};

use crate::canvas::BoxSpawnCounter;
use crate::ui::UiRootEntity;
use crate::windows::{AddBoxModalOverlay, spawn_add_box_modal};

pub struct ToolbarPlugin;

impl Plugin for ToolbarPlugin {
    fn build(&self, app: &mut App) {
        // 使用全域 observer，確保任何階層深度的按鈕點擊都能被攔截
        app.add_observer(on_add_box_click);
    }
}

pub fn spawn_toolbar_window(
    root: &mut ChildSpawnerCommands,
    env: &VutEnvironment,
    drag_boundary: Entity,
) {
    let entity = SubWindow::new("Toolbar", drag_boundary)
        .frosted(true)
        .state_key("win_toolbar")
        .absolute()
        .left(Val::Px(24.0))
        .top(Val::Px(76.0))
        .width(Val::Px(260.0))
        .height(Val::Auto)
        .flex_grow(0.0)
        .children((vut! {
            Column { pad_rem: 0.85, gap_rem: 0.6 } [
                BodyText::muted("Canvas tools & shape creation"),
                Row::center() { gap_rem: 0.5 } [
                    UiButton::solid("+ Add Box") { shape: ButtonShape::Pill }
                ]
            ]
        },))
        .spawn(root, env);

    root.commands().entity(entity).insert(ZIndex(10));
}

fn on_add_box_click(
    click: On<PointerClick>,
    children_q: Query<&Children>,
    text_q: Query<&Text>,
    mut commands: Commands,
    ui_root: Res<UiRootEntity>,
    existing_modal: Query<Entity, With<AddBoxModalOverlay>>,
    counter: Res<BoxSpawnCounter>,
) {
    let mut is_add_box = text_q
        .get(click.entity)
        .map(|t| t.0 == "+ Add Box")
        .unwrap_or(false);

    if !is_add_box {
        if let Ok(children) = children_q.get(click.entity) {
            for child in children.iter() {
                if text_q
                    .get(child)
                    .map(|t| t.0 == "+ Add Box")
                    .unwrap_or(false)
                {
                    is_add_box = true;
                    break;
                }
            }
        }
    }

    if !is_add_box || !existing_modal.is_empty() {
        return;
    }

    let default_name = format!("Box {}", counter.0 + 4);
    spawn_add_box_modal(&mut commands, ui_root.0, default_name);
}
