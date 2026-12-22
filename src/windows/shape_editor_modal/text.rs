use super::{ShapeEditorScrollBody, ShapeEditorWindow};
use crate::canvas::{
    CanvasShape,
    shape::{ShapeKind, TextFormat, TextShape},
};
use crate::ime_input::ImeInputBox;
use crate::ime_input::{ImeInputOptions, spawn_ime_input_with_options};
use crate::ui::dropdown::{spawn_dropdown, spawn_dropdown_option};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use vut::{
    BodyText, ColorPicker, ColorPickerState, HasModifier, Slider, SliderState, ToggleSwitch,
    ToggleSwitchState, VutEnvironment, Widget,
};
use vut_core::OklchColor;

#[derive(Component)]
pub(super) struct Draft {
    text: TextShape,
    language: String,
}

#[derive(Component)]
enum Control {
    Color,
    Bold,
    Italic,
    Underline,
}
#[derive(Component)]
struct FontSizeSlider;
#[derive(Component)]
struct FontPalette(String);

#[derive(SystemParam)]
pub(super) struct Inputs<'w, 's> {
    content: Query<'w, 's, (&'static Draft, &'static ImeInputBox)>,
    toggles: Query<'w, 's, (&'static Control, &'static ToggleSwitchState)>,
    sizes: Query<'w, 's, &'static SliderState, With<FontSizeSlider>>,
    colors: Query<'w, 's, (&'static FontPalette, &'static ColorPickerState)>,
}
impl Inputs<'_, '_> {
    pub fn read(&self, shape: &CanvasShape) -> Result<CanvasShape, String> {
        let (draft, input) = self
            .content
            .single()
            .map_err(|_| "Missing text input".to_owned())?;
        let value = &input.value;
        if value.trim().is_empty() {
            return Err("Enter some text before saving.".into());
        }
        let mut next = shape.clone();
        let mut text = draft.text.clone();
        let style = &mut text.style;
        if let Ok(slider) = self.sizes.single() {
            let size = slider.current.round() as u8;
            if size != style.font_size.unwrap_or(16) {
                style.font_size = Some(size);
            }
        }
        for (field, toggle) in &self.toggles {
            let flag = match field {
                Control::Bold => &mut style.bold,
                Control::Italic => &mut style.italic,
                Control::Underline => &mut style.underline,
                Control::Color => {
                    if !toggle.is_on {
                        style.font_color = None;
                    } else if let Ok((initial, picker)) = self.colors.single() {
                        let hex = picker.color.to_rgba().to_hex_string();
                        if style.font_color.is_none() || hex != initial.0 {
                            style.font_color = Some(hex);
                        }
                    }
                    continue;
                }
            };
            if toggle.is_on != flag.unwrap_or(false) {
                *flag = Some(toggle.is_on);
            }
        }
        if next.parent_id.is_some() {
            text.near = None;
        }
        next.kind = ShapeKind::Text(text);
        next.label = value.replace("\r\n", "\n").replace('\r', "\n");
        Ok(next)
    }
}

#[derive(Component)]
pub(super) struct PositionRow;
#[derive(Component)]
pub(super) struct LanguageRow;
#[derive(Component, Clone, Copy, PartialEq)]
enum Field {
    Format,
    Language,
    Position,
}

const POSITIONS: &[&str] = &[
    "Auto",
    "top-left",
    "top-center",
    "top-right",
    "center-left",
    "center-right",
    "bottom-left",
    "bottom-center",
    "bottom-right",
];

fn dropdown(
    parent: &mut ChildSpawnerCommands,
    env: &VutEnvironment,
    field: Field,
    initial: &str,
    options: Vec<&'static str>,
) {
    spawn_dropdown(
        parent,
        env,
        initial,
        190.,
        190.,
        Some(280.),
        field,
        move |menu| {
            for option in options {
                spawn_dropdown_option(menu, option, move |commands| {
                    commands.queue(move |world: &mut World| {
                        let Ok(mut draft) = world.query::<&mut Draft>().single_mut(world) else {
                            return;
                        };
                        match field {
                            Field::Format => {
                                draft.text.format = if option == "Block String" {
                                    TextFormat::Block(draft.language.clone())
                                } else {
                                    TextFormat::Plain
                                }
                            }
                            Field::Language => {
                                if let Some(&(tag, _)) = TextFormat::LANGUAGES
                                    .iter()
                                    .find(|(_, label)| *label == option)
                                {
                                    draft.language = tag.into();
                                    draft.text.format = TextFormat::Block(tag.into());
                                }
                            }
                            Field::Position => {
                                draft.text.near = (option != "Auto").then(|| option.to_owned())
                            }
                        }
                        for (key, mut label) in world.query::<(&Field, &mut Text)>().iter_mut(world)
                        {
                            if *key == field {
                                label.0 = option.to_owned();
                            }
                        }
                    });
                });
            }
        },
    );
}

pub(super) fn sync_position_visibility(
    editors: Query<&ShapeEditorWindow>,
    shapes: Query<&CanvasShape>,
    drafts: Query<&Draft>,
    mut languages: Query<&mut Node, (With<LanguageRow>, Without<PositionRow>)>,
    mut rows: Query<&mut Node, With<PositionRow>>,
) {
    let Ok(ed) = editors.single() else { return };
    if let Ok(draft) = drafts.single() {
        let display = if matches!(draft.text.format, TextFormat::Block(_)) {
            Display::Flex
        } else {
            Display::None
        };
        for mut node in &mut languages {
            if node.display != display {
                node.display = display;
            }
        }
    }
    let Ok(shape) = shapes.get(ed.shape_entity) else {
        return;
    };
    for mut node in &mut rows {
        let display = if shape.parent_id.is_some() {
            Display::None
        } else {
            Display::Flex
        };
        if node.display != display {
            node.display = display;
        }
    }
}

pub(super) fn spawn(
    win: &mut ChildSpawnerCommands,
    env: &VutEnvironment,
    shape: &CanvasShape,
    text: &TextShape,
    max_height: f32,
) {
    let language = match &text.format {
        TextFormat::Plain => "md",
        TextFormat::Block(lang) => lang.as_str(),
    };
    win.spawn(Node {
        width: Val::Percent(100.),
        flex_wrap: FlexWrap::Wrap,
        column_gap: Val::Px(14.),
        ..default()
    })
    .with_children(|options| {
        options
            .spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(8.),
                ..default()
            })
            .with_children(|win| {
                BodyText::muted("Format").spawn(win, env);
                dropdown(
                    win,
                    env,
                    Field::Format,
                    if matches!(text.format, TextFormat::Plain) {
                        "Plain text"
                    } else {
                        "Block String"
                    },
                    vec!["Plain text", "Block String"],
                );
            });
        options
            .spawn((
                LanguageRow,
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(8.),
                    ..default()
                },
            ))
            .with_children(|row| {
                BodyText::muted("Language").spawn(row, env);
                dropdown(
                    row,
                    env,
                    Field::Language,
                    TextFormat::language_name(language),
                    TextFormat::LANGUAGES
                        .iter()
                        .map(|(_, name)| *name)
                        .collect(),
                );
            });
        options
            .spawn((
                PositionRow,
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(8.),
                    ..default()
                },
            ))
            .with_children(|row| {
                BodyText::muted("Position (near) · SVG").spawn(row, env);
                dropdown(
                    row,
                    env,
                    Field::Position,
                    text.near.as_deref().unwrap_or("Auto"),
                    POSITIONS.to_vec(),
                );
            });
    });
    spawn_style(win, env, text);
    BodyText::muted("Content").spawn(win, env);
    let height = (max_height - 495.).clamp(80., 260.);
    win.spawn((
        ShapeEditorScrollBody,
        ScrollPosition::default(),
        Node {
            width: Val::Percent(100.),
            height: Val::Px(height),
            overflow: Overflow::scroll_y(),
            flex_direction: FlexDirection::Column,
            ..default()
        },
    ))
    .with_children(|viewport| {
        let input = spawn_ime_input_with_options(
            viewport,
            &shape.label,
            ImeInputOptions {
                allow_enter: true,
                ..default()
            },
        );
        viewport
            .commands()
            .entity(input)
            .insert(Draft {
                text: text.clone(),
                language: language.into(),
            })
            .entry::<Node>()
            .and_modify(move |mut node| {
                node.min_height = Val::Px(height);
                node.flex_shrink = 0.;
                node.align_items = AlignItems::FlexStart;
            });
    });
}

fn spawn_style(win: &mut ChildSpawnerCommands, env: &VutEnvironment, text: &TextShape) {
    let style = &text.style;
    let size = Slider::new("Font size")
        .min(8.)
        .max(100.)
        .initial_value(style.font_size.unwrap_or(16) as f32)
        .decimals(0)
        .with_label(true)
        .with_value_readout(true)
        .width(Val::Percent(100.))
        .spawn(win, env);
    win.commands().entity(size).insert(FontSizeSlider);
    win.spawn(Node {
        width: Val::Percent(100.),
        justify_content: JustifyContent::SpaceBetween,
        ..default()
    })
    .with_children(|row| {
        for (key, label, on) in [
            (Control::Color, "Custom color", style.font_color.is_some()),
            (Control::Bold, "Bold", style.bold.unwrap_or(false)),
            (Control::Italic, "Italic", style.italic.unwrap_or(false)),
            (
                Control::Underline,
                "Underline",
                style.underline.unwrap_or(false),
            ),
        ] {
            let id = ToggleSwitch::new(label).start_on(on).spawn(row, env);
            row.commands().entity(id).insert(key);
        }
    });
    let initial = super::basic::parse_hex_to_oklch(
        style.font_color.as_deref(),
        OklchColor::new(0.65, 0.18, 255.),
    );
    let color = ColorPicker::new("Font color", initial).spawn(win, env);
    win.commands()
        .entity(color)
        .insert(FontPalette(initial.to_rgba().to_hex_string()));
}
