use bevy::prelude::*;
use bevy::text::FontSize;
use vut::{GlassSurface, ThemedStyle, VutEnvironment};
use vut_core::TextRole;

use crate::app::MainCamera;
use crate::windows::{
    D2SourceCodePlugin, spawn_d2_source_code_window, spawn_d2_svg_window, spawn_toolbar_window,
};

#[derive(Resource)]
pub struct UiRootEntity(pub Entity);

pub struct WorkspaceUiPlugin;

impl Plugin for WorkspaceUiPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            crate::windows::toolbar::ToolbarPlugin,
            D2SourceCodePlugin,
            crate::windows::d2_svg::svg_img::SvgImgPlugin,
        ))
        .add_systems(Startup, spawn_workspace_ui)
        .add_systems(Update, crate::windows::d2_svg::sync_d2_svg_on_window_resize);
    }
}

pub fn spawn_workspace_ui(mut commands: Commands, camera: Res<MainCamera>) {
    let env = VutEnvironment::default();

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
        spawn_toolbar_window(root, &env, drag_boundary);
        spawn_d2_svg_window(root, &env, drag_boundary);
        spawn_d2_source_code_window(root, &env, drag_boundary);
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
        bar.spawn((
            Text::new("Drag boxes on canvas · Tools in floating windows"),
            TextFont {
                font_size: FontSize::Px(13.0),
                ..default()
            },
            ThemedStyle::text(TextRole::Caption, vut::InkRole::OnSurfaceMuted),
        ));
    });
}
