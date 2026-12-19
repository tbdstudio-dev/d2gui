use crate::ui::dropdown::{DropdownPortal, is_cursor_over_dropdown};
use bevy::prelude::*;
use bevy::text::FontSize;

#[cfg(target_arch = "wasm32")]
mod ime_bridge {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_name = readImeText)]
        pub fn read_ime_text() -> String;

        #[wasm_bindgen(js_name = readImeCursorPos)]
        pub fn read_ime_cursor_pos() -> usize;

        #[wasm_bindgen(js_name = focusImeInput, catch)]
        pub fn focus_ime_input(initial: &str) -> Result<(), JsValue>;
    }

    pub fn notify_js_focus(initial: &str) {
        let _ = focus_ime_input(initial);
    }
}

/// 內部唯一焦點狀態：全場同時最多只會有一個 ImeInputBox 擁有輸入焦點
#[derive(Resource, Default)]
struct ActiveImeFocus(Option<Entity>);

pub struct ImeInputPlugin;

impl Plugin for ImeInputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ActiveImeFocus>()
            .add_systems(
                PreUpdate,
                (handle_mouse_focus_click, unfocus_on_esc, sync_focus_state).chain(),
            )
            .add_systems(
                Update,
                (sync_ime_text, handle_fallback_typing, update_cursor_blink),
            );
    }
}

#[derive(Component)]
pub struct ImeInputBox {
    pub focused: bool,
    pub just_focused: bool,
    pub text_entity: Entity,
    pub cursor_entity: Entity,
    pub tail_entity: Entity,
    pub value: String,
    pub blink_timer: f32,
}

#[derive(Component)]
pub struct ImeInputText;

#[derive(Component)]
pub struct ImeCursor;

pub fn spawn_ime_input(
    parent: &mut ChildSpawnerCommands,
    initial_text: impl Into<String>,
) -> Entity {
    let initial = initial_text.into();
    let mut text_entity = Entity::PLACEHOLDER;
    let mut cursor_entity = Entity::PLACEHOLDER;
    let mut tail_entity = Entity::PLACEHOLDER;

    let box_entity = parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                min_height: Val::Px(38.0),
                padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)),
                border: UiRect::all(Val::Px(2.0)),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgb(0.12, 0.13, 0.16)),
            BorderColor::all(Color::srgb(0.35, 0.38, 0.45)),
            Pickable::default(),
        ))
        .with_children(|box_node| {
            text_entity = box_node
                .spawn((
                    ImeInputText,
                    Text::new(initial.clone()),
                    TextFont {
                        font_size: FontSize::Px(16.0),
                        ..default()
                    },
                    TextColor(Color::WHITE),
                    Pickable::IGNORE,
                ))
                .with_children(|text_parent| {
                    cursor_entity = text_parent
                        .spawn((
                            ImeCursor,
                            TextSpan::new("|"),
                            TextFont {
                                font_size: FontSize::Px(16.0),
                                ..default()
                            },
                            TextColor(Color::srgba(0.45, 0.75, 1.0, 1.0)),
                            Pickable::IGNORE,
                        ))
                        .id();

                    tail_entity = text_parent
                        .spawn((
                            TextSpan::new(""),
                            TextFont {
                                font_size: FontSize::Px(16.0),
                                ..default()
                            },
                            TextColor(Color::WHITE),
                            Pickable::IGNORE,
                        ))
                        .id();
                })
                .id();
        })
        .id();

    parent.commands().entity(box_entity).insert(ImeInputBox {
        focused: true,
        just_focused: true,
        text_entity,
        cursor_entity,
        tail_entity,
        value: initial,
        blink_timer: 0.0,
    });

    box_entity
}

/// 1. 透過滑鼠左鍵座標判定是否點在任何 ImeInputBox 內（不受 SubWindow 遮擋影響，並防下拉選單穿透）
fn handle_mouse_focus_click(
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    dropdown_q: Query<(&Node, &ComputedNode, &UiGlobalTransform), With<DropdownPortal>>,
    box_q: Query<
        (
            Entity,
            &ComputedNode,
            &UiGlobalTransform,
            Option<&GlobalZIndex>,
        ),
        With<ImeInputBox>,
    >,
    mut active_focus: ResMut<ActiveImeFocus>,
) {
    if !mouse_buttons.just_pressed(MouseButton::Left) {
        return;
    }

    let Ok(window) = windows.single() else {
        return;
    };
    if is_cursor_over_dropdown(window, &dropdown_q) {
        return;
    }
    let Some(cursor_pos) = window.cursor_position() else {
        return;
    };

    let scale = window.scale_factor();
    let physical_cursor = cursor_pos * scale;
    let mut best_hit: Option<(i32, Entity)> = None;

    for (entity, computed, transform, global_z) in &box_q {
        let size = computed.size();
        if size.x <= 0.0 || size.y <= 0.0 {
            continue;
        }
        let center = transform.translation;
        let half = size * 0.5;
        let min = center - half;
        let max = center + half;

        if physical_cursor.x >= min.x
            && physical_cursor.x <= max.x
            && physical_cursor.y >= min.y
            && physical_cursor.y <= max.y
        {
            let z = global_z.map(|g| g.0).unwrap_or(0);
            if best_hit.map(|(best_z, _)| z >= best_z).unwrap_or(true) {
                best_hit = Some((z, entity));
            }
        }
    }

    active_focus.0 = best_hit.map(|(_, e)| e);
}
/// 2. 按下 Esc 鍵時解除焦點
fn unfocus_on_esc(
    mut key_events: MessageReader<bevy::input::keyboard::KeyboardInput>,
    mut active_focus: ResMut<ActiveImeFocus>,
) {
    use bevy::input::ButtonState;
    use bevy::input::keyboard::Key;

    for ev in key_events.read() {
        if ev.state == ButtonState::Pressed && matches!(ev.logical_key, Key::Escape) {
            active_focus.0 = None;
        }
    }
}

/// 3. 同步 ActiveImeFocus 狀態到所有 ImeInputBox
fn sync_focus_state(
    mut active_focus: ResMut<ActiveImeFocus>,
    mut all_boxes: Query<(Entity, &mut ImeInputBox, &mut BorderColor)>,
) {
    let mut newly_added_focus = None;

    for (entity, input, _) in &mut all_boxes {
        if input.is_added() && input.focused {
            newly_added_focus = Some(entity);
        }
    }

    let force_sync = newly_added_focus.is_some();
    if let Some(new_entity) = newly_added_focus {
        active_focus.0 = Some(new_entity);
    }

    if let Some(target) = active_focus.0 {
        if all_boxes.get(target).is_err() {
            active_focus.0 = None;
        }
    }

    if !active_focus.is_changed() && !force_sync {
        return;
    }

    for (entity, mut input, mut border) in &mut all_boxes {
        let should_focus = active_focus.0 == Some(entity);
        input.focused = should_focus;
        input.blink_timer = 0.0;

        if should_focus {
            input.just_focused = true;
            *border = BorderColor::all(Color::srgb(0.35, 0.65, 1.0));

            #[cfg(target_arch = "wasm32")]
            ime_bridge::notify_js_focus(&input.value);
        } else {
            input.just_focused = false;
            *border = BorderColor::all(Color::srgb(0.35, 0.38, 0.45));
        }
    }
}

fn sync_ime_text(
    mut box_q: Query<&mut ImeInputBox>,
    mut text_q: Query<&mut Text, With<ImeInputText>>,
    mut span_q: Query<&mut TextSpan>,
) {
    #[cfg(target_arch = "wasm32")]
    {
        for mut input in &mut box_q {
            if !input.focused {
                continue;
            }
            if input.just_focused {
                ime_bridge::notify_js_focus(&input.value);
                input.just_focused = false;
                continue;
            }

            let current = ime_bridge::read_ime_text();
            let pos = ime_bridge::read_ime_cursor_pos();
            let byte_idx = current
                .char_indices()
                .nth(pos)
                .map(|(i, _)| i)
                .unwrap_or(current.len());

            let before = &current[..byte_idx];
            let after = &current[byte_idx..];

            if let Ok(mut text) = text_q.get_mut(input.text_entity) {
                if text.0 != before {
                    text.0 = before.to_string();
                    input.blink_timer = 0.0;
                }
            }
            if let Ok(mut tail) = span_q.get_mut(input.tail_entity) {
                if tail.0 != after {
                    tail.0 = after.to_string();
                    input.blink_timer = 0.0;
                }
            }

            // 只有當文字真的變動時才賦值，避免每幀觸發 Changed<ImeInputBox> 把 D2 防抖動不斷重置
            if input.value != current {
                input.value = current;
            }
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (&mut box_q, &mut text_q, &mut span_q);
    }
}

fn handle_fallback_typing(
    mut key_events: MessageReader<bevy::input::keyboard::KeyboardInput>,
    mut box_q: Query<&mut ImeInputBox>,
    mut text_q: Query<&mut Text, With<ImeInputText>>,
) {
    use bevy::input::ButtonState;
    use bevy::input::keyboard::Key;

    for ev in key_events.read() {
        if ev.state != ButtonState::Pressed {
            continue;
        }
        for mut input in &mut box_q {
            if !input.focused {
                continue;
            }
            if let Ok(mut text) = text_q.get_mut(input.text_entity) {
                match &ev.logical_key {
                    Key::Backspace => {
                        text.0.pop();
                        input.value = text.0.clone();
                        input.blink_timer = 0.0;
                    }
                    Key::Character(ch) => {
                        if !ch.chars().all(|c| c.is_control()) {
                            text.0.push_str(ch.as_str());
                            input.value = text.0.clone();
                            input.blink_timer = 0.0;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

fn update_cursor_blink(
    time: Res<Time>,
    mut box_q: Query<&mut ImeInputBox>,
    mut cursor_q: Query<&mut TextColor, With<ImeCursor>>,
) {
    let visible_color = TextColor(Color::srgba(0.45, 0.75, 1.0, 1.0));
    let hidden_color = TextColor(Color::srgba(0.45, 0.75, 1.0, 0.0));
    for mut input in &mut box_q {
        let Ok(mut color) = cursor_q.get_mut(input.cursor_entity) else {
            continue;
        };
        if !input.focused {
            *color = hidden_color;
            continue;
        }
        input.blink_timer = (input.blink_timer + time.delta_secs()) % 1.0;
        *color = if input.blink_timer < 0.5 {
            visible_color
        } else {
            hidden_color
        };
    }
}
