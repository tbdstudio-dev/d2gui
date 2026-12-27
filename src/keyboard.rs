use bevy::prelude::*;

use crate::canvas::action::DragState;
use crate::ime_input::ImeInputBox;
use crate::windows::ActiveModalGuard;

/// Unified high-level keyboard actions shared by popups, canvas tools, and toolbar shortcuts.
#[derive(Event, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keyboard {
    Confirm,
    Cancel,
    ImportD2,
    ConnectMode,
    DeleteMode,
    AddShape,
    Undo,
    Redo,
    CycleLayout,
    CycleDirection,
    CycleEngine,
    ToggleSketch,
    CycleTheme { reverse: bool },
}

pub struct KeyboardPlugin;

impl Plugin for KeyboardPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, dispatch_keyboard);
    }
}

#[cfg(target_arch = "wasm32")]
mod ime_key_bridge {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_name = takeImeAction)]
        pub fn take_ime_action() -> String;
    }
}

fn poll_ime_action() -> Option<Keyboard> {
    #[cfg(target_arch = "wasm32")]
    {
        match ime_key_bridge::take_ime_action().as_str() {
            "cancel" => Some(Keyboard::Cancel),
            "confirm" => Some(Keyboard::Confirm),
            _ => None,
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        None
    }
}

pub(crate) fn dispatch_keyboard(
    keys: Res<ButtonInput<KeyCode>>,
    modal: ActiveModalGuard,
    inputs: Query<&ImeInputBox>,
    drag: Option<Res<DragState>>,
    mut commands: Commands,
) {
    use KeyCode::*;

    let primary = keys.any_pressed([ControlLeft, ControlRight, SuperLeft, SuperRight]);
    let shift = keys.any_pressed([ShiftLeft, ShiftRight]);
    let alt = keys.any_pressed([AltLeft, AltRight]);
    let enter = keys.just_pressed(Enter) || keys.just_pressed(NumpadEnter);
    let focused_input = inputs.iter().find(|b| b.focused);
    let ime_action = if focused_input.is_some() || modal.is_any_open() {
        poll_ime_action()
    } else {
        None
    };

    // 1. Modals/popups own Escape (cancel) and Enter (confirm).
    if modal.is_any_open() {
        if keys.just_pressed(Escape) || ime_action == Some(Keyboard::Cancel) {
            commands.trigger(Keyboard::Cancel);
        } else if ime_action == Some(Keyboard::Confirm) {
            commands.trigger(Keyboard::Confirm);
        } else if enter {
            let in_multiline = focused_input.is_some_and(|b| b.allow_enter);
            if !in_multiline || primary {
                commands.trigger(Keyboard::Confirm);
            }
        }
        return;
    }

    // 2. Escape inside a non-modal input (e.g. D2 Source Code) unfocuses it via Cancel.
    if ime_action == Some(Keyboard::Cancel) {
        commands.trigger(Keyboard::Cancel);
        return;
    }

    // 3. While typing in a non-modal input or dragging, suppress toolbar shortcuts.
    if focused_input.is_some() || drag.is_some_and(|d| d.0.is_some()) {
        return;
    }

    // 3. Escape exits active canvas tool modes.
    if keys.just_pressed(Escape) {
        commands.trigger(Keyboard::Cancel);
        return;
    }

    // 4. Undo / Redo with primary modifier.
    if primary {
        if keys.just_pressed(KeyY) || (keys.just_pressed(KeyZ) && shift) {
            commands.trigger(Keyboard::Redo);
        } else if keys.just_pressed(KeyZ) {
            commands.trigger(Keyboard::Undo);
        }
        return;
    }

    if alt {
        return;
    }

    // 5. Single-key toolbar shortcuts.
    let action = if keys.just_pressed(KeyI) {
        Some(Keyboard::ImportD2)
    } else if keys.just_pressed(KeyC) {
        Some(Keyboard::ConnectMode)
    } else if keys.just_pressed(KeyD)
        || keys.just_pressed(Delete)
        || keys.just_pressed(Backspace)
    {
        Some(Keyboard::DeleteMode)
    } else if keys.just_pressed(KeyA) {
        Some(Keyboard::AddShape)
    } else if keys.just_pressed(KeyL) {
        Some(Keyboard::CycleLayout)
    } else if keys.just_pressed(KeyR) {
        Some(Keyboard::CycleDirection)
    } else if keys.just_pressed(KeyE) {
        Some(Keyboard::CycleEngine)
    } else if keys.just_pressed(KeyS) {
        Some(Keyboard::ToggleSketch)
    } else if keys.just_pressed(KeyT) {
        Some(Keyboard::CycleTheme { reverse: shift })
    } else {
        None
    };

    if let Some(action) = action {
        commands.trigger(action);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::windows::BlockingModal;

    #[derive(Resource, Default)]
    struct Log(Vec<Keyboard>);

    fn app() -> App {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<DragState>()
            .init_resource::<Log>()
            .add_plugins(KeyboardPlugin)
            .add_observer(|ev: On<Keyboard>, mut log: ResMut<Log>| {
                log.0.push(*ev.event());
            });
        app
    }

    #[test]
    fn modal_handles_escape_and_enter_and_blocks_toolbar_shortcuts() {
        let mut app = app();
        app.world_mut().spawn(BlockingModal);

        for key in [KeyCode::KeyA, KeyCode::KeyC, KeyCode::KeyS] {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(key);
            app.update();
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .clear();
        }
        assert!(app.world().resource::<Log>().0.is_empty());

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Escape);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Enter);
        app.update();
        assert_eq!(
            app.world().resource::<Log>().0,
            vec![Keyboard::Cancel, Keyboard::Confirm]
        );
    }

    #[test]
    fn toolbar_shortcuts_dispatch_when_no_modal_is_open() {
        let mut app = app();
        for (key, expected) in [
            (KeyCode::KeyI, Keyboard::ImportD2),
            (KeyCode::KeyC, Keyboard::ConnectMode),
            (KeyCode::KeyD, Keyboard::DeleteMode),
            (KeyCode::KeyA, Keyboard::AddShape),
            (KeyCode::KeyL, Keyboard::CycleLayout),
            (KeyCode::KeyR, Keyboard::CycleDirection),
            (KeyCode::KeyE, Keyboard::CycleEngine),
            (KeyCode::KeyS, Keyboard::ToggleSketch),
            (KeyCode::KeyT, Keyboard::CycleTheme { reverse: false }),
        ] {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(key);
            app.update();
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .clear();
            assert_eq!(app.world().resource::<Log>().0.last(), Some(&expected));
        }
    }
}
