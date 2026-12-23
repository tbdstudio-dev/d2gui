use crate::canvas::shape::{Dimensions, ShapeKind};
use crate::ime_input::ImeInputBox;
use bevy::prelude::*;
use vut::{BodyText, VutEnvironment, Widget};

#[derive(Component, Clone, Copy)]
pub(super) enum Axis {
    Width,
    Height,
}

pub(super) fn spawn(win: &mut ChildSpawnerCommands, env: &VutEnvironment, dims: Dimensions) {
    win.spawn(Node {
        column_gap: Val::Px(12.),
        flex_shrink: 0.,
        ..default()
    })
    .with_children(|row| {
        for (axis, label, value) in [
            (Axis::Width, "D2 Width (px, auto)", dims.width),
            (Axis::Height, "D2 Height (px, auto)", dims.height),
        ] {
            row.spawn(Node {
                flex_basis: Val::ZERO,
                flex_grow: 1.,
                min_width: Val::ZERO,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.),
                ..default()
            })
            .with_children(|cell| {
                BodyText::muted(label).spawn(cell, env);
                let id = super::members::input(
                    cell,
                    &value.map(|n| n.to_string()).unwrap_or_default(),
                    100.,
                );
                cell.commands().entity(id).insert(axis);
            });
        }
    });
}

pub(super) fn read(
    fields: &Query<(&Axis, &ImeInputBox)>,
    kind: &ShapeKind,
) -> Result<Dimensions, String> {
    parse(
        fields
            .iter()
            .map(|(&axis, input)| (axis, input.value.as_str())),
        kind,
    )
}

fn parse<'a>(
    values: impl Iterator<Item = (Axis, &'a str)>,
    kind: &ShapeKind,
) -> Result<Dimensions, String> {
    let mut dims = Dimensions::default();
    for (axis, input) in values {
        let raw = input.trim();
        if raw.is_empty() {
            continue;
        }
        let n = raw
            .parse::<u32>()
            .ok()
            .filter(|&n| n > 0)
            .ok_or("Use positive whole pixels, or leave blank for auto.")?;
        match axis {
            Axis::Width => dims.width = Some(n),
            Axis::Height => dims.height = Some(n),
        }
    }
    if Dimensions::equal_sides(kind) && dims.width.zip(dims.height).is_some_and(|(w, h)| w != h) {
        return Err(
            "Circle and square need equal sides. Leave one field blank or enter equal values."
                .into(),
        );
    }
    Ok(dims)
}

#[test]
fn dimensions_allow_auto_and_validate_fixed_sides() {
    let read = |kind, w, h| {
        parse(
            [(Axis::Width, w), (Axis::Height, h)].into_iter(),
            &ShapeKind::from_d2(kind),
        )
    };
    assert_eq!(read("rectangle", "", " ").unwrap(), Dimensions::default());
    for bad in ["0", "-4", "3.5", "auto"] {
        assert!(read("rectangle", bad, "").is_err());
    }
    for kind in ["circle", "square"] {
        assert!(read(kind, "80", "90").is_err());
        assert!(read(kind, "80", "80").is_ok());
        assert_eq!(read(kind, "", "90").unwrap().height, Some(90));
    }
}
