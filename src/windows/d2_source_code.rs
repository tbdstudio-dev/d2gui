mod graph_to_code;

use crate::canvas::CanvasShape;
use crate::ime_input::{ImeInputBox, ImeInputText, spawn_ime_input};
use crate::ui::UiRootEntity;
use bevy::prelude::*;
use graph_to_code::{on_canvas_arrow_added, on_canvas_shape_added};

use vut::{Column, HasModifier, VutEnvironment, Widget, docking::window::SubWindow, vut};

const INITIAL_WIN_W: f32 = 540.0;
const INITIAL_WIN_H: f32 = 580.0;
const MIN_TEXTAREA_SIZE: f32 = 500.0;

#[derive(Component)]
pub struct D2SourceCodeWindow;

#[derive(Component)]
pub struct D2SourceCodeTextArea;

/// 保存最新的 D2 程式碼，確保視窗關閉後再開啟資料不會遺失
#[derive(Resource, Default)]
pub struct D2SourceState {
    pub code: String,
}

/// 供外部（如 Top Bar）觸發視窗顯示/隱藏的事件
#[derive(Event)]
pub struct ToggleD2SourceWindow;

pub struct D2SourceCodePlugin;

impl Plugin for D2SourceCodePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<D2SourceState>()
            .add_systems(Startup, init_d2_source_code_window)
            .add_systems(Update, (handle_textarea_enter_key, sync_textarea_to_state))
            .add_observer(on_canvas_shape_added)
            .add_observer(on_canvas_arrow_added)
            .add_observer(on_toggle_d2_source_window);
    }
}

fn init_d2_source_code_window(
    mut commands: Commands,
    ui_root: Res<UiRootEntity>,
    all_shapes: Query<&CanvasShape>,
    mut state: ResMut<D2SourceState>,
) {
    let initial_code = if all_shapes.is_empty() {
        String::from("範例")
    } else {
        all_shapes
            .iter()
            .map(|b| b.to_string())
            .collect::<Vec<_>>()
            .join("\n")
    };

    state.code = initial_code.clone();
    spawn_d2_source_window(&mut commands, ui_root.0, initial_code);
}

/// 抽取成獨立函式，讓 Startup 與「重新開啟」共用
fn spawn_d2_source_window(commands: &mut Commands, drag_boundary: Entity, initial_code: String) {
    let env = VutEnvironment::default();

    commands.entity(drag_boundary).with_children(|root| {
        let win_entity = SubWindow::new("D2 Source Code", drag_boundary)
            .frosted(true)
            .state_key("win_d2_source_code")
            .absolute()
            .right(Val::Px(24.0))
            .top(Val::Px(76.0))
            .width(Val::Px(INITIAL_WIN_W))
            .height(Val::Px(INITIAL_WIN_H))
            .flex_grow(0.0)
            .children((vut! {
                Column { pad_rem: 0.75, gap_rem: 0.5 }
            },))
            .spawn(root, &env);

        root.commands()
            .entity(win_entity)
            .insert((ZIndex(15), D2SourceCodeWindow))
            .with_children(|win| {
                win.spawn(Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(12.0),
                    top: Val::Px(46.0),
                    right: Val::Px(12.0),
                    bottom: Val::Px(12.0),
                    ..default()
                })
                .with_children(|parent| {
                    let shape_entity = spawn_ime_input(parent, initial_code);
                    parent.commands().entity(shape_entity).insert((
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
            });
    });
}

/// 當使用者在輸入框打字時，即時備份進 D2SourceState
fn sync_textarea_to_state(
    area_q: Query<&ImeInputBox, (With<D2SourceCodeTextArea>, Changed<ImeInputBox>)>,
    mut state: ResMut<D2SourceState>,
) {
    if let Ok(input) = area_q.single() {
        if state.code != input.value {
            state.code = input.value.clone();
        }
    }
}

/// 收到切換事件時：開著就銷毀，關著就用保存的程式碼重建
fn on_toggle_d2_source_window(
    _trigger: On<ToggleD2SourceWindow>,
    mut commands: Commands,
    win_q: Query<Entity, With<D2SourceCodeWindow>>,
    ui_root: Res<UiRootEntity>,
    state: Res<D2SourceState>,
) {
    if let Ok(win_entity) = win_q.single() {
        commands.entity(win_entity).despawn();
    } else {
        spawn_d2_source_window(&mut commands, ui_root.0, state.code.clone());
    }
}

/// 支援多行 TextArea 按下 Enter 換行
fn handle_textarea_enter_key(
    mut key_events: MessageReader<bevy::input::keyboard::KeyboardInput>,
    mut textarea_q: Query<&mut ImeInputBox, With<D2SourceCodeTextArea>>,
    mut text_q: Query<&mut Text, With<ImeInputText>>,
) {
    use bevy::input::ButtonState;
    use bevy::input::keyboard::Key;

    for ev in key_events.read() {
        if ev.state != ButtonState::Pressed {
            continue;
        }
        if matches!(ev.logical_key, Key::Enter) {
            for mut input in &mut textarea_q {
                if !input.focused {
                    continue;
                }
                if let Ok(mut text) = text_q.get_mut(input.text_entity) {
                    text.0.push('\n');
                    input.value = text.0.clone();
                    input.blink_timer = 0.0;
                }
            }
        }
    }
}
