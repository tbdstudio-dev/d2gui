pub mod dropdown;

use crate::app::{MainCamera, setup_core};
use crate::windows::d2_source_code::ToggleD2SourceWindow;
use crate::windows::d2_svg::ToggleD2SvgWindow;
use crate::windows::toolbar::ToggleToolbarWindow;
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
            ToolbarPlugin,
            D2SourceCodePlugin,
            SvgImgPlugin,
            ArrowEditorPlugin,
            ShapeEditorPlugin,
            AddShapeModalPlugin,
            ImportD2ModalPlugin,
        ))
        .add_systems(PreStartup, spawn_workspace_ui.after(setup_core))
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

fn spawn_top_bar(root: &mut ChildSpawnerCommands) {
    root.spawn((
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
            right.spawn((
                Text::new("Drag shapes on canvas ·"),
                TextFont {
                    font_size: FontSize::Px(13.0),
                    ..default()
                },
                ThemedStyle::text(TextRole::Caption, vut::InkRole::OnSurfaceMuted),
            ));

            spawn_toggle_btn(right, "Toolbar", || ToggleToolbarWindow);
            spawn_toggle_btn(right, "2D SVG", || ToggleD2SvgWindow);
            spawn_toggle_btn(right, "D2 Code", || ToggleD2SourceWindow);
        });
    });
}

fn spawn_toggle_btn<E: Event + for<'a> Event<Trigger<'a>: Default>>(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    make_event: impl Fn() -> E + Send + Sync + 'static,
) {
    parent
        .spawn((
            Node {
                padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            ThemedStyle::glass(2),
            GlassSurface::frosted(2),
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
        .observe(move |_click: On<PointerClick>, mut commands: Commands| {
            commands.trigger(make_event());
        });
}
