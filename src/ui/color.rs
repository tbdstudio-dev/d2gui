//! Shared D2 color control. An empty field delegates color selection to the theme.
use crate::ime_input::{ImeInputBox, spawn_ime_input};
use bevy::prelude::*;
use bevy::text::FontSize;

#[derive(Component, Clone, Copy, PartialEq)]
pub(crate) enum Paint {
    Font,
    Fill,
    Stroke,
}

#[derive(Component)]
pub(crate) struct ColorField {
    paint: Paint,
    original: Option<String>,
    chip: Entity,
    label: Entity,
    title: &'static str,
}

pub(crate) type Fields<'w, 's> = Query<'w, 's, (&'static ColorField, &'static ImeInputBox)>;

fn parse(raw: &str, original: Option<&str>) -> Result<Option<String>, &'static str> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(None);
    }
    if Some(raw) == original {
        return Ok(Some(raw.to_owned()));
    }
    let digits = raw.strip_prefix('#').unwrap_or(raw);
    if !matches!(digits.len(), 3 | 6) || !digits.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("Enter a HEX color (#RGB or #RRGGBB), or clear the field for Auto.");
    }
    let digits = if digits.len() == 3 {
        digits.chars().flat_map(|c| [c, c]).collect()
    } else {
        digits.to_owned()
    };
    Ok(Some(format!("#{}", digits.to_ascii_uppercase())))
}

pub(crate) fn read(fields: &Fields, paint: Paint) -> Result<Option<String>, &'static str> {
    let Some((field, input)) = fields.iter().find(|(f, _)| f.paint == paint) else {
        return Err("Missing color field.");
    };
    parse(&input.value, field.original.as_deref())
}

fn replace(
    id: Entity,
    value: &str,
    inputs: &mut Query<&mut ImeInputBox>,
    texts: &mut Query<&mut Text>,
) {
    if let Ok(mut input) = inputs.get_mut(id) {
        input.value = value.into();
        input.cursor_byte = value.len();
        input.selection_anchor = None;
        if let Ok(mut text) = texts.get_mut(input.text_entity) {
            text.0 = value.into();
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod browser {
    use wasm_bindgen::prelude::*;
    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_name = openD2Color)]
        pub fn open(id: &str, hex: &str);
        #[wasm_bindgen(js_name = takeD2Color)]
        pub fn take() -> Option<String>;
    }
}

pub(super) fn sync(
    mut inputs: Query<&mut ImeInputBox>,
    fields: Query<(Entity, &ColorField)>,
    mut texts: Query<&mut Text>,
    mut chips: Query<&mut BackgroundColor>,
    mut labels: Query<&mut TextColor>,
) {
    #[cfg(target_arch = "wasm32")]
    if !fields.is_empty()
        && let Some(result) = browser::take()
        && let Some((id, hex)) = result.split_once(':')
        && let Some((entity, _)) = fields.iter().find(|(e, _)| e.to_bits().to_string() == id)
    {
        replace(entity, hex, &mut inputs, &mut texts);
    }
    for (id, field) in &fields {
        let Ok(input) = inputs.get_mut(id) else {
            continue;
        };
        if !input.is_changed() {
            continue;
        }
        let result = parse(&input.value, field.original.as_deref());
        let ok = result.is_ok();
        let color = result
            .ok()
            .flatten()
            .and_then(|s| Srgba::hex(&s).ok())
            .map(Color::Srgba);
        if let Ok(mut chip) = chips.get_mut(field.chip) {
            chip.0 = color.unwrap_or(Color::srgb(0.19, 0.23, 0.29));
        }
        if let Ok(mut label) = texts.get_mut(field.label) {
            label.0 = if ok {
                field.title
            } else {
                "Invalid HEX · use #RGB or #RRGGBB"
            }
            .into();
        }
        if let Ok(mut ink) = labels.get_mut(field.label) {
            ink.0 = if ok {
                Color::srgb(0.75, 0.8, 0.86)
            } else {
                Color::srgb(1., 0.42, 0.42)
            };
        }
    }
}

pub(crate) fn spawn(parent: &mut ChildSpawnerCommands, paint: Paint, original: Option<&str>) {
    let title = match paint {
        Paint::Fill => "Fill · HEX",
        Paint::Stroke => "Stroke · HEX",
        Paint::Font => "Font color · HEX",
    };
    parent
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(4.),
            flex_shrink: 0.,
            ..default()
        })
        .with_children(|group| {
            let label = group
                .spawn((
                    Text::new(title),
                    TextFont {
                        font_size: FontSize::Px(13.),
                        ..default()
                    },
                    TextColor(Color::WHITE),
                    Pickable::IGNORE,
                ))
                .id();
            group
                .spawn(Node {
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(5.),
                    flex_wrap: FlexWrap::Wrap,
                    row_gap: Val::Px(4.),
                    ..default()
                })
                .with_children(|row| {
                    spawn_controls(row, paint, original, label, title);
                });
        });
}

fn spawn_controls(
    row: &mut ChildSpawnerCommands,
    paint: Paint,
    original: Option<&str>,
    label: Entity,
    title: &'static str,
) {
    let chip = row
        .spawn((
            Node {
                width: Val::Px(32.),
                height: Val::Px(32.),
                border: UiRect::all(Val::Px(1.)),
                border_radius: BorderRadius::all(Val::Px(6.)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::NONE),
            BorderColor::all(Color::srgb(0.7, 0.75, 0.8)),
        ))
        .id();
    let id = spawn_ime_input(row, original.unwrap_or(""));
    row.commands()
        .entity(id)
        .insert(ColorField {
            paint,
            original: original.map(str::to_owned),
            chip,
            label,
            title,
        })
        .entry::<Node>()
        .and_modify(|mut node| {
            node.width = Val::Px(104.);
            node.min_height = Val::Px(32.);
            node.padding = UiRect::axes(Val::Px(6.), Val::Px(4.));
            node.overflow = Overflow::clip();
        });
    row.commands()
        .entity(id)
        .entry::<ImeInputBox>()
        .and_modify(|mut input| {
            input.focused = false;
            input.just_focused = false;
        });
    #[cfg(target_arch = "wasm32")]
    attach_picker(row, chip, id);
    spawn_swatches(row, id);
}

#[cfg(target_arch = "wasm32")]
fn attach_picker(row: &mut ChildSpawnerCommands, chip: Entity, id: Entity) {
    row.commands()
        .entity(chip)
        .with_children(|chip| {
            chip.spawn((
                Text::new("+"),
                TextFont {
                    font_size: FontSize::Px(16.),
                    ..default()
                },
                TextColor(Color::WHITE),
                TextBackgroundColor(Color::BLACK.with_alpha(0.42)),
                Pickable::IGNORE,
            ));
        })
        .observe(
            move |mut click: On<PointerClick>, inputs: Query<&ImeInputBox>| {
                click.propagate(false);
                if click.button == PointerButton::Primary
                    && let Ok(input) = inputs.get(id)
                {
                    let hex = parse(&input.value, None).ok().flatten();
                    browser::open(
                        &id.to_bits().to_string(),
                        hex.as_deref().unwrap_or("#3488F9"),
                    );
                }
            },
        );
}

fn spawn_swatches(row: &mut ChildSpawnerCommands, id: Entity) {
    for value in [
        "#F34B55", "#FF9829", "#F5D349", "#29C587", "#3488F9", "#985BE9", "#FFFFFF", "#000000", "",
    ] {
        let auto = value.is_empty();
        let color = Srgba::hex(value)
            .map(Color::Srgba)
            .unwrap_or(Color::srgb(0.2, 0.24, 0.3));
        let mut button = row.spawn((
            Node {
                width: Val::Px(if auto { 40. } else { 18. }),
                height: Val::Px(if auto { 26. } else { 18. }),
                border_radius: BorderRadius::all(Val::Px(if auto { 5. } else { 9. })),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(color),
        ));
        if auto {
            button.with_children(|b| {
                b.spawn((
                    Text::new("Auto"),
                    TextFont {
                        font_size: FontSize::Px(12.),
                        ..default()
                    },
                    Pickable::IGNORE,
                ));
            });
        }
        button.observe(
            move |mut click: On<PointerClick>,
                  mut inputs: Query<&mut ImeInputBox>,
                  mut texts: Query<&mut Text>| {
                click.propagate(false);
                if click.button == PointerButton::Primary {
                    replace(id, value, &mut inputs, &mut texts);
                }
            },
        );
    }
}

#[test]
fn colors_normalize_hex_preserve_imports_and_allow_auto() {
    assert_eq!(parse(" #a0F ", None).unwrap().as_deref(), Some("#AA00FF"));
    assert_eq!(parse("aa239C", None).unwrap().as_deref(), Some("#AA239C"));
    assert_eq!(parse("red", Some("red")).unwrap().as_deref(), Some("red"));
    assert_eq!(parse("", Some("red")).unwrap(), None);
    for bad in ["#1", "#ffgg00", "#12345", "#aabbccff", "##0ff", "中文字"] {
        assert!(parse(bad, None).is_err());
    }
}
