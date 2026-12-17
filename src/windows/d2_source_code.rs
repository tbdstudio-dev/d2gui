use bevy::prelude::*;
use vut::{Column, HasModifier, VutEnvironment, Widget, docking::window::SubWindow, vut};

use crate::ime_input::{ImeInputBox, ImeInputText, spawn_ime_input};

const INITIAL_WIN_W: f32 = 540.0;
const INITIAL_WIN_H: f32 = 580.0;
const MIN_TEXTAREA_SIZE: f32 = 500.0;

#[derive(Component)]
pub struct D2SourceCodeWindow;

#[derive(Component)]
pub struct D2SourceCodeTextArea;

pub struct D2SourceCodePlugin;

impl Plugin for D2SourceCodePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (setup_source_textarea, handle_textarea_enter_key));
    }
}

pub fn spawn_d2_source_code_window(
    root: &mut ChildSpawnerCommands,
    env: &VutEnvironment,
    drag_boundary: Entity,
) {
    let win_entity = SubWindow::new("D2 Source Code", drag_boundary)
        .frosted(true)
        .state_key("win_d2_source_code")
        .absolute()
        .left(Val::Px(850.0))
        .top(Val::Px(76.0))
        .width(Val::Px(INITIAL_WIN_W))
        .height(Val::Px(INITIAL_WIN_H))
        .flex_grow(0.0)
        .children((vut! {
            Column { pad_rem: 0.75, gap_rem: 0.5 }
        },))
        .spawn(root, env);

    root.commands()
        .entity(win_entity)
        .insert((ZIndex(15), D2SourceCodeWindow));
}

fn setup_source_textarea(
    mut commands: Commands,
    win_q: Query<Entity, Added<D2SourceCodeWindow>>,
    children_q: Query<&Children>,
    node_q: Query<&Node>,
) {
    for win_entity in &win_q {
        let target_container =
            find_inner_column(win_entity, &children_q, &node_q).unwrap_or(win_entity);

        let initial_code = String::from("範例");

        commands.entity(target_container).with_children(|parent| {
            // 直接呼叫專案裡原本就會動的 spawn_ime_input
            let box_entity = spawn_ime_input(parent, initial_code);

            // 把原本單行的外觀覆寫成 500x500 多行輸入框，並確保 ZIndex 高於視窗背景
            parent.commands().entity(box_entity).insert((
                D2SourceCodeTextArea,
                ZIndex(5),
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    min_width: Val::Px(MIN_TEXTAREA_SIZE),
                    min_height: Val::Px(MIN_TEXTAREA_SIZE),
                    padding: UiRect::all(Val::Px(12.0)),
                    border: UiRect::all(Val::Px(2.0)),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::FlexStart,
                    overflow: Overflow::scroll_y(),
                    ..default()
                },
            ));
        });
    }
}

fn find_inner_column(
    root: Entity,
    children_q: &Query<&Children>,
    node_q: &Query<&Node>,
) -> Option<Entity> {
    let Ok(children) = children_q.get(root) else {
        return None;
    };
    for child in children.iter() {
        if let Ok(node) = node_q.get(child) {
            if node.flex_direction == FlexDirection::Column && child != root {
                if let Some(deeper) = find_inner_column(child, children_q, node_q) {
                    return Some(deeper);
                }
                return Some(child);
            }
        }
        if let Some(found) = find_inner_column(child, children_q, node_q) {
            return Some(found);
        }
    }
    None
}

/// 支援多行 TextArea 按下 Enter 換行
fn handle_textarea_enter_key(
    mut key_events: MessageReader<bevy::input::keyboard::KeyboardInput>,
    mut box_q: Query<&mut ImeInputBox, With<D2SourceCodeTextArea>>,
    mut text_q: Query<&mut Text, With<ImeInputText>>,
) {
    use bevy::input::ButtonState;
    use bevy::input::keyboard::Key;

    for ev in key_events.read() {
        if ev.state != ButtonState::Pressed {
            continue;
        }
        if matches!(ev.logical_key, Key::Enter) {
            for mut input in &mut box_q {
                if !input.focused {
                    continue;
                }
                if let Ok(mut text) = text_q.get_mut(input.text_entity) {
                    text.0.push('\n');
                    input.blink_timer = 0.0;
                }
            }
        }
    }
}
