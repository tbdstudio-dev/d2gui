use crate::ui::dropdown::{DropdownPortal, is_cursor_over_dropdown};
use bevy::prelude::*;
use bevy::text::{ComputedTextBlock, FontSize, TextCursorStyle, TextLayoutInfo, TextReadWriteMode};
use parley::layout::{Affinity, Cursor, Selection};

#[cfg(target_arch = "wasm32")]
mod ime_bridge {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_name = readImeText)]
        pub fn read_ime_text() -> String;

        #[wasm_bindgen(js_name = readImeOffset)]
        pub fn read_ime_offset(anchor: bool) -> usize;

        #[wasm_bindgen(js_name = focusImeInput, catch)]
        pub fn focus_ime_input(
            initial: &str,
            anchor: usize,
            focus: usize,
            allow_enter: bool,
        ) -> Result<(), JsValue>;

        #[wasm_bindgen(js_name = blurImeInput)]
        pub fn blur_ime_input();
    }

    pub fn notify_js_focus(input: &super::ImeInputBox) {
        let offset = |byte| {
            input.value[..input.value.floor_char_boundary(byte)]
                .encode_utf16()
                .count()
        };
        let focus = offset(input.cursor_byte);
        let anchor = input.selection_anchor.map(offset).unwrap_or(focus);
        let _ = focus_ime_input(&input.value, anchor, focus, input.allow_enter);
    }
}

/// 內部唯一焦點狀態：全場同時最多只會有一個 ImeInputBox 擁有輸入焦點
#[derive(Resource, Default)]
struct ActiveImeFocus(Option<Entity>);

pub struct ImeInputPlugin;

impl Plugin for ImeInputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ActiveImeFocus>()
            .add_observer(
                |ev: On<crate::keyboard::Keyboard>, mut active_focus: ResMut<ActiveImeFocus>| {
                    if *ev.event() == crate::keyboard::Keyboard::Cancel {
                        active_focus.0 = None;
                    }
                },
            )
            .add_systems(
                PreUpdate,
                (handle_mouse_focus_click, unfocus_on_esc, sync_focus_state).chain(),
            )
            .add_systems(
                Update,
                (
                    sync_ime_text,
                    #[cfg(not(target_arch = "wasm32"))]
                    handle_fallback_typing,
                    update_cursor_blink,
                )
                    .chain(),
            )
            .add_systems(
                PostUpdate,
                (position_cursor, highlight_selection).after(bevy::ui::UiSystems::PostLayout),
            );
    }
}

#[derive(Component)]
pub struct ImeInputBox {
    pub focused: bool,
    pub just_focused: bool,
    pub text_entity: Entity,
    pub cursor_entity: Entity,
    pub cursor_byte: usize,
    pub selection_anchor: Option<usize>,
    pub allow_enter: bool,
    affinity: Affinity,
    pub value: String,
    pub blink_timer: f32,
}

#[derive(Component)]
pub struct ImeInputText;

#[derive(Component)]
pub struct ImeCursor;

#[derive(Default)]
pub struct ImeInputOptions {
    /// Allow Enter to insert a newline. Independent of visual line wrapping.
    pub allow_enter: bool,
    pub wrap: bevy::text::LineBreak,
}

pub fn spawn_ime_input(
    parent: &mut ChildSpawnerCommands,
    initial_text: impl Into<String>,
) -> Entity {
    spawn_ime_input_with_options(parent, initial_text, default())
}

pub(crate) fn spawn_ime_input_with_options(
    parent: &mut ChildSpawnerCommands,
    initial_text: impl Into<String>,
    options: ImeInputOptions,
) -> Entity {
    let initial = initial_text.into();
    let mut text_entity = Entity::PLACEHOLDER;
    let mut cursor_entity = Entity::PLACEHOLDER;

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
            // Keep the measured text node a leaf so layout uses its intrinsic size.
            box_node
                .spawn(Node {
                    width: Val::Percent(100.),
                    min_width: Val::ZERO,
                    min_height: Val::Px(18.),
                    flex_direction: FlexDirection::Column,
                    ..default()
                })
                .with_children(|line| {
                    text_entity = line
                        .spawn((
                            ImeInputText,
                            TextReadWriteMode::ReadOnly,
                            TextCursorStyle {
                                unfocused_selection_color: Color::srgba(0.16, 0.49, 0.95, 0.58),
                                ..default()
                            },
                            Node {
                                width: Val::Percent(100.),
                                min_width: Val::ZERO,
                                flex_shrink: 0.,
                                ..default()
                            },
                            Text::new(initial.clone()),
                            TextLayout::linebreak(options.wrap),
                            TextFont {
                                font_size: FontSize::Px(16.0),
                                ..default()
                            },
                            TextColor(Color::WHITE),
                            Pickable::IGNORE,
                        ))
                        .id();
                    cursor_entity = line
                        .spawn((
                            ImeCursor,
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(0.),
                                top: Val::Px(0.),
                                width: Val::Px(1.5),
                                height: Val::Px(18.),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.45, 0.75, 1.)),
                            Visibility::Hidden,
                            Pickable::IGNORE,
                        ))
                        .id();
                });
        })
        .id();

    parent.commands().entity(box_entity).insert(ImeInputBox {
        focused: true,
        just_focused: true,
        text_entity,
        cursor_entity,
        cursor_byte: initial.len(),
        selection_anchor: None,
        allow_enter: options.allow_enter,
        affinity: Affinity::Downstream,
        value: initial,
        blink_timer: 0.0,
    });

    box_entity
}

/// 1. 透過滑鼠左鍵座標判定是否點在任何 ImeInputBox 內（不受 SubWindow 遮擋影響，並防下拉選單穿透）
fn handle_mouse_focus_click(
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut drag: Local<Option<(Entity, usize, Vec2)>>,
    windows: Query<&Window>,
    dropdown_q: Query<(&Node, &ComputedNode, &UiGlobalTransform), With<DropdownPortal>>,
    box_q: Query<
        (
            Entity,
            &ComputedNode,
            &UiGlobalTransform,
            &bevy::ui::ComputedStackIndex,
            Option<&bevy::ui::CalculatedClip>,
        ),
        With<ImeInputBox>,
    >,
    mut inputs: Query<&mut ImeInputBox>,
    texts: Query<(&ComputedTextBlock, &ComputedNode, &UiGlobalTransform), With<ImeInputText>>,
    mut active_focus: ResMut<ActiveImeFocus>,
) {
    let pressed = mouse_buttons.just_pressed(MouseButton::Left);
    if pressed {
        *drag = None;
    }
    if !pressed && drag.is_none() {
        return;
    }

    let Ok(window) = windows.single() else {
        return;
    };
    if pressed && is_cursor_over_dropdown(window, &dropdown_q) {
        return;
    }
    let Some(cursor_pos) = window.cursor_position() else {
        return;
    };

    let scale = window.scale_factor();
    let physical_cursor = cursor_pos * scale;
    if let Some((entity, anchor, last)) = *drag {
        if !mouse_buttons.pressed(MouseButton::Left) || active_focus.0 != Some(entity) {
            *drag = None;
            return;
        }
        if last == physical_cursor {
            return;
        }
        *drag = Some((entity, anchor, physical_cursor));
        if let Ok(mut input) = inputs.get_mut(entity)
            && let Ok((block, node, transform)) = texts.get(input.text_entity)
            && let Some(cursor) =
                cursor_at_click(block.buffer(), transform, node.size(), physical_cursor)
        {
            input.select_to(anchor, cursor);
        }
        return;
    }
    let mut best_hit: Option<(u32, Entity)> = None;

    for (entity, computed, transform, stack, clip) in &box_q {
        if computed.contains_point(*transform, physical_cursor)
            && clip.is_none_or(|c| c.contains_point(physical_cursor))
        {
            let z = stack.0;
            if best_hit.map(|(best_z, _)| z >= best_z).unwrap_or(true) {
                best_hit = Some((z, entity));
            }
        }
    }

    active_focus.0 = best_hit.map(|(_, e)| e);
    let Some((_, entity)) = best_hit else { return };
    let Ok(mut input) = inputs.get_mut(entity) else {
        return;
    };
    let Ok((block, node, transform)) = texts.get(input.text_entity) else {
        return;
    };
    let Some(cursor) = cursor_at_click(block.buffer(), transform, node.size(), physical_cursor)
    else {
        return;
    };
    let anchor = if input.focused && keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
        input.selection_anchor.unwrap_or(input.cursor_byte)
    } else {
        cursor.index()
    };
    input.select_to(anchor, cursor);
    *drag = Some((entity, anchor, physical_cursor));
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

    #[cfg(target_arch = "wasm32")]
    if active_focus.0.is_none() {
        ime_bridge::blur_ime_input();
    }

    for (entity, mut input, mut border) in &mut all_boxes {
        let should_focus = active_focus.0 == Some(entity);
        input.focused = should_focus;
        input.blink_timer = 0.0;

        if should_focus {
            input.just_focused = true;
            *border = BorderColor::all(Color::srgb(0.35, 0.65, 1.0));
        } else {
            input.selection_anchor = None;
            input.just_focused = false;
            *border = BorderColor::all(Color::srgb(0.35, 0.38, 0.45));
        }
    }
}

impl ImeInputBox {
    fn select_to(&mut self, anchor: usize, cursor: Cursor) {
        let anchor = self.value.floor_char_boundary(anchor);
        self.cursor_byte = self.value.floor_char_boundary(cursor.index());
        self.selection_anchor = (anchor != self.cursor_byte).then_some(anchor);
        self.affinity = cursor.affinity();
        self.blink_timer = 0.;
        self.just_focused = true;
    }
}

#[cfg(any(target_arch = "wasm32", test))]
fn byte_from_utf16(text: &str, mut units: usize) -> usize {
    for (byte, ch) in text.char_indices() {
        if units < ch.len_utf16() {
            return byte;
        }
        units -= ch.len_utf16();
    }
    text.len()
}

// Bevy draws these rectangles behind the glyphs and clips them to the viewport.
fn highlight_selection(
    boxes: Query<Ref<ImeInputBox>>,
    mut texts: Query<(Ref<ComputedTextBlock>, &mut TextLayoutInfo), With<ImeInputText>>,
) {
    for input in &boxes {
        let Ok((block, mut info)) = texts.get_mut(input.text_entity) else {
            continue;
        };
        if !input.focused || input.selection_anchor.is_none() {
            if !info.selection_rects.is_empty() {
                info.selection_rects.clear();
            }
            continue;
        }
        if !input.is_changed() && !block.is_changed() && !info.is_changed() {
            continue;
        }
        let layout = block.buffer();
        let selection = Selection::new(
            Cursor::from_byte_index(
                layout,
                input.selection_anchor.unwrap(),
                Affinity::Downstream,
            ),
            Cursor::from_byte_index(layout, input.cursor_byte, input.affinity),
        );
        info.selection_rects.clear();
        selection.geometry_with(layout, |r, _| {
            info.selection_rects.push(Rect::new(
                r.x0 as f32,
                r.y0 as f32,
                r.x1 as f32,
                r.y1 as f32,
            ))
        });
    }
}

fn sync_ime_text(
    mut box_q: Query<&mut ImeInputBox>,
    mut text_q: Query<&mut Text, With<ImeInputText>>,
) {
    #[cfg(target_arch = "wasm32")]
    {
        for mut input in &mut box_q {
            if !input.focused {
                continue;
            }
            if input.just_focused {
                input.cursor_byte = input.value.floor_char_boundary(input.cursor_byte);
                ime_bridge::notify_js_focus(&input);
                input.just_focused = false;
                continue;
            }

            let current = ime_bridge::read_ime_text();
            let byte_idx = byte_from_utf16(&current, ime_bridge::read_ime_offset(false));
            let anchor = byte_from_utf16(&current, ime_bridge::read_ime_offset(true));
            let selection = (anchor != byte_idx).then_some(anchor);
            if input.cursor_byte != byte_idx
                || input.value != current
                || input.selection_anchor != selection
            {
                input.cursor_byte = byte_idx;
                input.selection_anchor = selection;
                input.affinity = Affinity::Downstream;
                input.blink_timer = 0.;
            }
            if input.value != current {
                if let Ok(mut text) = text_q.get_mut(input.text_entity) {
                    text.0.clone_from(&current);
                }
                input.value = current;
            }
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (&mut box_q, &mut text_q);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn handle_fallback_typing(
    keys: Res<ButtonInput<KeyCode>>,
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
                if ev.key_code == KeyCode::KeyA
                    && keys.any_pressed([
                        KeyCode::AltLeft,
                        KeyCode::AltRight,
                        KeyCode::ControlLeft,
                        KeyCode::ControlRight,
                        KeyCode::SuperLeft,
                        KeyCode::SuperRight,
                    ])
                {
                    input.selection_anchor = (!input.value.is_empty()).then_some(0);
                    input.cursor_byte = input.value.len();
                    continue;
                }
                let pos = text.0.floor_char_boundary(input.cursor_byte);
                let anchor = text
                    .0
                    .floor_char_boundary(input.selection_anchor.unwrap_or(pos));
                let mut range = anchor.min(pos)..anchor.max(pos);
                let replacement = match &ev.logical_key {
                    Key::Enter if input.allow_enter => "\n",
                    Key::Backspace | Key::Delete if !range.is_empty() => "",
                    Key::Backspace if pos > 0 => {
                        range.start = text.0.floor_char_boundary(pos - 1);
                        ""
                    }
                    Key::Character(ch) if !ch.chars().all(|c| c.is_control()) => ch.as_str(),
                    _ => continue,
                };
                let next = range.start + replacement.len();
                text.0.replace_range(range, replacement);
                input.selection_anchor = None;
                input.value.clone_from(&text.0);
                input.cursor_byte = next;
                input.affinity = Affinity::Downstream;
                input.blink_timer = 0.;
            }
        }
    }
}

fn update_cursor_blink(
    time: Res<Time>,
    mut boxes: Query<&mut ImeInputBox>,
    mut cursors: Query<&mut Visibility, With<ImeCursor>>,
) {
    for mut input in &mut boxes {
        let Ok(mut visibility) = cursors.get_mut(input.cursor_entity) else {
            continue;
        };
        if input.focused {
            let timer = (input.blink_timer + time.delta_secs()) % 1.;
            input.bypass_change_detection().blink_timer = timer;
        }
        visibility.set_if_neq(
            if input.focused && input.selection_anchor.is_none() && input.blink_timer < 0.5 {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            },
        );
    }
}

// The cursor is an overlay. Moving it never splits or reshapes the text.
fn position_cursor(
    boxes: Query<&ImeInputBox>,
    texts: Query<(&ComputedTextBlock, &ComputedNode), With<ImeInputText>>,
    mut cursors: Query<&mut Node, With<ImeCursor>>,
) {
    for input in &boxes {
        if !input.focused {
            continue;
        }
        let Ok((block, node)) = texts.get(input.text_entity) else {
            continue;
        };
        let Ok(mut cursor) = cursors.get_mut(input.cursor_entity) else {
            continue;
        };
        let layout = block.buffer();
        let rect =
            Cursor::from_byte_index(layout, input.cursor_byte, input.affinity).geometry(layout, 1.);
        let scale = node.inverse_scale_factor();
        let left = Val::Px(rect.x0 as f32 * scale);
        let top = Val::Px(rect.y0 as f32 * scale);
        let height = Val::Px(((rect.y1 - rect.y0) as f32 * scale).max(16.));
        if (cursor.left, cursor.top, cursor.height) != (left, top, height) {
            cursor.left = left;
            cursor.top = top;
            cursor.height = height;
        }
    }
}

#[cfg(test)]
#[test]
fn moving_caret_keeps_text_in_one_measured_leaf() {
    let mut world = World::new();
    let mut input_id = Entity::PLACEHOLDER;
    world.commands().spawn_empty().with_children(|parent| {
        input_id = spawn_ime_input(parent, "中🙂ab\n");
    });
    world.flush();
    let input = world.get::<ImeInputBox>(input_id).unwrap();
    let (text, caret) = (input.text_entity, input.cursor_entity);
    assert!(world.get::<Children>(text).is_none());
    assert_eq!(world.get::<ChildOf>(text), world.get::<ChildOf>(caret));
    assert_eq!(
        world.get::<Node>(caret).unwrap().position_type,
        PositionType::Absolute
    );
    assert!(world.get::<TextSpan>(caret).is_none());
    let mut schedule = Schedule::default();
    schedule.add_systems(position_cursor);
    for offset in [0, 3, 7, 10] {
        world.get_mut::<ImeInputBox>(input_id).unwrap().cursor_byte = offset;
        schedule.run(&mut world);
        assert_eq!(world.get::<Text>(text).unwrap().0, "中🙂ab\n");
    }
}

fn cursor_at_click(
    layout: &parley::Layout<bevy::text::TextBrush>,
    transform: &UiGlobalTransform,
    size: Vec2,
    physical_cursor: Vec2,
) -> Option<Cursor> {
    // The text transform already includes the viewport scroll and input padding.
    let point = transform.try_inverse()?.transform_point2(physical_cursor) + size * 0.5;
    if point.y >= layout.height() {
        return Some(Cursor::from_byte_index(
            layout,
            usize::MAX,
            Affinity::Downstream,
        ));
    }
    Some(Cursor::from_point(layout, point.x, point.y.max(0.)))
}

#[cfg(test)]
#[test]
fn clicks_use_scrolled_text_coordinates_and_utf8_boundaries() {
    let mut fonts = parley::FontContext::new();
    let data = std::fs::read("assets/font.ttf").unwrap();
    let families = fonts.collection.register_fonts(data.into(), None);
    let family = fonts
        .collection
        .family_name(families[0].0)
        .unwrap()
        .to_owned();
    let mut context = parley::LayoutContext::new();
    let text = "abc\n中文ab";
    let mut builder = context.ranged_builder(&mut fonts, text, 2., true);
    builder.push_default(parley::StyleProperty::FontFamily(family.as_str().into()));
    let mut layout = builder.build(text);
    layout.break_all_lines(None);
    let size = Vec2::new(layout.width(), layout.height());
    let origin = Vec2::new(105., -25.);
    let transform = UiGlobalTransform::from_translation(origin + size * 0.5);
    for byte in [0, 1, 3, 4, 7, 10, text.len()] {
        let rect =
            Cursor::from_byte_index(&layout, byte, Affinity::Downstream).geometry(&layout, 1.);
        let point = origin + Vec2::new(rect.x0 as f32, (rect.y0 + rect.y1) as f32 / 2.);
        assert_eq!(
            cursor_at_click(&layout, &transform, size, point)
                .unwrap()
                .index(),
            byte
        );
    }
    assert_eq!(
        cursor_at_click(&layout, &transform, size, origin + Vec2::Y * 500.)
            .unwrap()
            .index(),
        text.len()
    );
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
fn enter_only_inserts_at_the_caret_when_enabled() {
    use bevy::input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
    };
    let mut app = App::new();
    app.init_resource::<ButtonInput<KeyCode>>()
        .add_message::<KeyboardInput>()
        .add_systems(Update, handle_fallback_typing);
    let world = app.world_mut();
    world.commands().spawn_empty().with_children(|parent| {
        spawn_ime_input(parent, "中a");
        spawn_ime_input_with_options(
            parent,
            "中a",
            ImeInputOptions {
                allow_enter: true,
                ..default()
            },
        );
    });
    world.flush();
    for mut input in world.query::<&mut ImeInputBox>().iter_mut(world) {
        input.cursor_byte = "中".len();
    }
    world.write_message(KeyboardInput {
        key_code: KeyCode::Enter,
        logical_key: Key::Enter,
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    });
    app.update();
    let world = app.world_mut();
    let values: Vec<_> = world
        .query::<&ImeInputBox>()
        .iter(world)
        .map(|i| i.value.as_str())
        .collect();
    assert_eq!(values, ["中a", "中\na"]);
}

#[test]
fn utf16_selection_handles_surrogate_pairs() {
    let text = "甲🙂b";
    assert_eq!([0, 1, 3, 4].map(|i| byte_from_utf16(text, i)), [0, 3, 7, 8]);
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
fn alt_a_and_backwards_selection_replace_only_selected_text() {
    use bevy::input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
    };
    let mut app = App::new();
    app.init_resource::<ButtonInput<KeyCode>>()
        .add_message::<KeyboardInput>()
        .add_systems(Update, handle_fallback_typing);
    let mut id = Entity::PLACEHOLDER;
    let world = app.world_mut();
    world.commands().spawn_empty().with_children(|p| {
        id = spawn_ime_input(p, "甲🙂b");
    });
    world.flush();
    let mut input = world.get_mut::<ImeInputBox>(id).unwrap();
    input.selection_anchor = Some(7);
    input.cursor_byte = 3;
    let key = |key_code, ch: &str| KeyboardInput {
        key_code,
        logical_key: Key::Character(ch.into()),
        state: ButtonState::Pressed,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    };
    world.write_message(key(KeyCode::KeyX, "x"));
    app.update();
    assert_eq!(app.world().get::<ImeInputBox>(id).unwrap().value, "甲xb");
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::AltLeft);
    app.world_mut().write_message(key(KeyCode::KeyA, "a"));
    app.update();
    let input = app.world().get::<ImeInputBox>(id).unwrap();
    assert_eq!((input.selection_anchor, input.cursor_byte), (Some(0), 5));
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .release(KeyCode::AltLeft);
    app.world_mut().write_message(key(KeyCode::KeyY, "y"));
    app.update();
    let input = app.world().get::<ImeInputBox>(id).unwrap();
    assert_eq!(input.value, "y");
    assert_eq!(input.selection_anchor, None);
}
