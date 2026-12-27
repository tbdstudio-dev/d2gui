mod boards;
use boards::BoardWindow;
pub(crate) mod color;
pub mod dropdown;
pub(crate) mod hand;

use crate::app::{MainCamera, setup_core};
use crate::windows::about::{AboutPlugin, AboutWindow, ToggleAboutWindow};
use crate::windows::d2_source_code::{D2SourceWindow, ToggleD2SourceWindow};
use crate::windows::d2_svg::{D2SvgWindow, ToggleD2SvgWindow};
use crate::windows::toolbar::{ToggleToolbarWindow, ToolbarWindow};
use crate::windows::{
    AddShapeModalPlugin, ArrowEditorPlugin, D2SourceCodePlugin, ImportD2ModalPlugin,
    ShapeEditorPlugin, SvgImgPlugin, ToolbarPlugin,
};
use bevy::prelude::*;
use bevy::text::FontSize;
use vut::{GlassSurface, ThemedStyle, VutEnvironment};
use vut_core::TextRole;

#[derive(Resource)]
pub struct UiRootEntity(pub Entity);

pub struct WorkspaceUiPlugin;

impl Plugin for WorkspaceUiPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            dropdown::DropdownPlugin,
            boards::BoardPlugin,
            hand::HandPlugin,
            AboutPlugin,
            ToolbarPlugin,
            D2SourceCodePlugin,
            SvgImgPlugin,
            ArrowEditorPlugin,
            ShapeEditorPlugin,
            AddShapeModalPlugin,
            ImportD2ModalPlugin,
        ))
        .add_systems(
            PostUpdate,
            (close_workspace_windows, sync_window_toggles).chain(),
        )
        .add_systems(PreStartup, spawn_workspace_ui.after(setup_core))
        .add_systems(Update, color::sync)
        .add_systems(Update, crate::windows::d2_svg::sync_d2_svg_on_window_resize);
    }
}

pub fn spawn_workspace_ui(mut commands: Commands, camera: Res<MainCamera>) {
    let _env = VutEnvironment::default();

    let drag_boundary = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(Val::Px(14.0)),
                row_gap: Val::Px(10.0),
                ..default()
            },
            UiTargetCamera(camera.0),
            Pickable::IGNORE,
        ))
        .id();

    commands.insert_resource(UiRootEntity(drag_boundary));

    commands.entity(drag_boundary).with_children(|root| {
        spawn_top_bar(root);
    });
}

#[derive(Component)]
pub(crate) struct TopBar;

fn spawn_top_bar(root: &mut ChildSpawnerCommands) {
    root.spawn((
        TopBar,
        Node {
            width: Val::Percent(100.0),
            padding: UiRect::axes(Val::Px(16.0), Val::Px(9.0)),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            ..default()
        },
        ThemedStyle::glass(3),
        GlassSurface::frosted(3),
    ))
    .with_children(|bar| {
        bar.spawn((
            Text::new("SVG Canvas Editor"),
            TextFont {
                font_size: FontSize::Px(18.0),
                ..default()
            },
            ThemedStyle::text(TextRole::Title, vut::InkRole::OnSurface),
        ));

        bar.spawn(Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: Val::Px(8.0),
            ..default()
        })
        .with_children(|right| {
            boards::spawn_status(right);

            spawn_toggle_btn(right, "Toolbar", WindowToggle::Toolbar);
            spawn_toggle_btn(right, "Board Types", WindowToggle::Boards);
            spawn_toggle_btn(right, "2D SVG", WindowToggle::D2Svg);
            spawn_toggle_btn(right, "D2 Code", WindowToggle::D2Source);
            spawn_toggle_btn(right, "About", WindowToggle::About);
        });
    });
}

#[derive(Component, Clone, Copy)]
enum WindowToggle {
    Toolbar,
    Boards,
    D2Svg,
    D2Source,
    About,
}

// Vut hides the window on ×. Match the top-bar toggle's despawn behavior
// so the next click opens a fresh window instead of removing a hidden one.
fn close_workspace_windows(
    mut closed: MessageReader<vut::SubWindowClosed>,
    windows: Query<
        (),
        Or<(
            With<ToolbarWindow>,
            With<BoardWindow>,
            With<D2SvgWindow>,
            With<D2SourceWindow>,
            With<AboutWindow>,
        )>,
    >,
    mut commands: Commands,
) {
    for event in closed.read() {
        if windows.contains(event.window) {
            commands.entity(event.window).try_despawn();
        }
    }
}

fn toggle_colors(open: bool) -> (BackgroundColor, BorderColor) {
    let (fill, edge) = if open {
        (Color::srgb(0.14, 0.32, 0.55), Color::srgb(0.38, 0.65, 0.96))
    } else {
        (Color::srgb(0.10, 0.12, 0.15), Color::srgba(1., 1., 1., 0.2))
    };
    (BackgroundColor(fill), BorderColor::all(edge))
}

fn sync_window_toggles(
    toolbar: Query<(), With<ToolbarWindow>>,
    boards: Query<(), With<BoardWindow>>,
    svg: Query<(), With<D2SvgWindow>>,
    source: Query<(), With<D2SourceWindow>>,
    about: Query<(), With<AboutWindow>>,
    mut buttons: Query<(&WindowToggle, &mut BackgroundColor, &mut BorderColor)>,
) {
    for (toggle, mut bg, mut border) in &mut buttons {
        let open = match toggle {
            WindowToggle::Boards => !boards.is_empty(),
            WindowToggle::Toolbar => !toolbar.is_empty(),
            WindowToggle::D2Svg => !svg.is_empty(),
            WindowToggle::D2Source => !source.is_empty(),
            WindowToggle::About => !about.is_empty(),
        };
        let (fill, edge) = toggle_colors(open);
        bg.set_if_neq(fill);
        border.set_if_neq(edge);
    }
}

fn spawn_toggle_btn(parent: &mut ChildSpawnerCommands, label: &str, toggle: WindowToggle) {
    parent
        .spawn((
            Node {
                padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            toggle,
            toggle_colors(false),
        ))
        .with_children(|btn| {
            btn.spawn((
                Text::new(label),
                TextFont {
                    font_size: FontSize::Px(13.0),
                    ..default()
                },
                ThemedStyle::text(TextRole::Body, vut::InkRole::OnSurface),
            ));
        })
        .observe(
            move |_click: On<PointerClick>, mut commands: Commands| match toggle {
                WindowToggle::Boards => commands.trigger(boards::Toggle),
                WindowToggle::Toolbar => commands.trigger(ToggleToolbarWindow),
                WindowToggle::D2Svg => commands.trigger(ToggleD2SvgWindow),
                WindowToggle::D2Source => commands.trigger(ToggleD2SourceWindow),
                WindowToggle::About => commands.trigger(ToggleAboutWindow),
            },
        );
}

#[test]
fn window_buttons_track_independent_close_and_reopen() {
    let mut app = App::new();
    app.add_message::<vut::SubWindowClosed>().add_systems(
        PostUpdate,
        (close_workspace_windows, sync_window_toggles).chain(),
    );
    let world = app.world_mut();
    let buttons = [
        WindowToggle::Toolbar,
        WindowToggle::D2Svg,
        WindowToggle::D2Source,
        WindowToggle::About,
    ]
    .map(|toggle| world.spawn((toggle, toggle_colors(false))).id());
    let toolbar = world.spawn(ToolbarWindow).id();
    let svg = world.spawn(D2SvgWindow).id();
    world.spawn(D2SourceWindow);
    let check = |app: &App, expected: [bool; 4]| {
        for (button, open) in buttons.into_iter().zip(expected) {
            let (bg, border) = toggle_colors(open);
            assert_eq!(app.world().get::<BackgroundColor>(button), Some(&bg));
            assert_eq!(app.world().get::<BorderColor>(button), Some(&border));
        }
    };
    app.update();
    check(&app, [true, true, true, false]);
    let about = app.world_mut().spawn(AboutWindow).id();
    app.world_mut()
        .write_message(vut::SubWindowClosed { window: toolbar });
    app.world_mut().despawn(svg);
    app.update();
    check(&app, [false, false, true, true]);
    app.world_mut()
        .write_message(vut::SubWindowClosed { window: about });
    app.world_mut().spawn(ToolbarWindow);
    app.update();
    check(&app, [true, false, true, false]);
}
