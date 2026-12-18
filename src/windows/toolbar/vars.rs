use bevy::picking::events::PointerClick;
use bevy::prelude::*;

use super::spawn_text_tool_button;
use super::tooltip::{GlobalTooltipBubble, hide_global_tooltip};
use crate::canvas::CanvasVars;

#[derive(Component)]
pub enum VarsToolBtn {
    Sketch,
    Theme,
    LayoutEngine,
}

pub fn spawn_vars_controls(row: &mut ChildSpawnerCommands) {
    spawn_text_tool_button(row, "Sketch: on", "Toggle Sketch Mode (d2-config)")
        .insert(VarsToolBtn::Sketch)
        .observe(on_vars_tool_click);

    spawn_text_tool_button(row, "Theme: 200", "Cycle Theme ID (d2-config)")
        .insert(VarsToolBtn::Theme)
        .observe(on_vars_tool_click);

    spawn_text_tool_button(row, "dagre", "Switch Layout Engine (dagre / elk)")
        .insert(VarsToolBtn::LayoutEngine)
        .observe(on_vars_tool_click);
}

fn on_vars_tool_click(
    mut click: On<PointerClick>,
    mut commands: Commands,
    vars_q: Query<(Entity, &CanvasVars)>,
    btn_q: Query<(&VarsToolBtn, &Children)>,
    mut text_q: Query<&mut Text>,
    mut tip_q: Query<&mut Visibility, With<GlobalTooltipBubble>>,
) {
    click.propagate(false);
    hide_global_tooltip(&mut tip_q);

    let Ok((kind, children)) = btn_q.get(click.entity) else {
        return;
    };

    let mut vars_snapshot = vars_q.single().map(|(_, v)| v.clone()).unwrap_or_default();

    let new_label = match kind {
        VarsToolBtn::Sketch => {
            vars_snapshot.sketch = !vars_snapshot.sketch;
            format!(
                "Sketch: {}",
                if vars_snapshot.sketch { "on" } else { "off" }
            )
        }
        VarsToolBtn::Theme => {
            vars_snapshot.theme_id = match vars_snapshot.theme_id {
                200 => 0,
                0 => 1,
                1 => 300,
                _ => 200,
            };
            format!("Theme: {}", vars_snapshot.theme_id)
        }
        VarsToolBtn::LayoutEngine => {
            vars_snapshot.layout_engine = vars_snapshot.layout_engine.next();
            vars_snapshot.layout_engine.as_d2().to_string()
        }
    };

    if let Ok((entity, _)) = vars_q.single() {
        commands.entity(entity).insert(vars_snapshot);
    } else {
        commands.spawn(vars_snapshot);
    }

    for &child in children {
        if let Ok(mut text) = text_q.get_mut(child) {
            text.0 = new_label.clone();
        }
    }
}
