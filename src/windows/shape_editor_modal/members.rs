use super::ShapeEditorScrollBody;
use crate::{
    canvas::{CanvasShape, shape::ShapeKind},
    ime_input::{ImeInputBox, spawn_ime_input},
};
use bevy::{ecs::system::SystemParam, prelude::*};
use vut::{BodyText, UiButton, VutEnvironment, Widget};

#[derive(Component)]
struct MemberList {
    label: Entity,
}

#[derive(Component)]
pub(super) enum MemberInputs {
    Field(Entity, Entity),
    Method(Entity, Entity),
    Column(Entity, Entity, Entity),
}
pub(super) fn input(row: &mut ChildSpawnerCommands, value: &str, width: f32) -> Entity {
    let e = spawn_ime_input(row, value);
    row.commands()
        .entity(e)
        .entry::<Node>()
        .and_modify(move |mut node| {
            node.width = Val::Percent(width);
            node.min_width = Val::Px(0.);
            node.padding = UiRect::axes(Val::Px(7.), Val::Px(6.));
            node.overflow = Overflow::clip();
        });
    row.commands()
        .entity(e)
        .entry::<ImeInputBox>()
        .and_modify(|mut b| {
            b.focused = false;
            b.just_focused = false;
        });
    e
}

pub(super) fn spawn_row(
    parent: &mut ChildSpawnerCommands,
    build: impl FnOnce(&mut ChildSpawnerCommands) -> MemberInputs,
) {
    let env = VutEnvironment::default();
    let mut row = parent.spawn(Node {
        width: Val::Percent(100.),
        align_items: AlignItems::Center,
        flex_shrink: 0.,
        column_gap: Val::Px(6.),
        ..default()
    });
    let id = row.id();
    row.with_children(|row| {
        let inputs = build(row);
        UiButton::ghost("×")
            .on_click(move |cmds| {
                cmds.entity(id).try_despawn();
            })
            .spawn(row, &env);
        row.commands().entity(id).insert(inputs);
    });
}

pub(super) fn spawn(
    win: &mut ChildSpawnerCommands,
    env: &VutEnvironment,
    label: &str,
    max_h: f32,
    heading: &'static str,
    hint: &'static str,
    build: impl FnOnce(&mut ChildSpawnerCommands),
    actions: &[(&'static str, fn(&mut ChildSpawnerCommands))],
) {
    BodyText::muted(heading).spawn(win, env);
    let label = spawn_ime_input(win, label);
    BodyText::muted(hint).spawn(win, env);
    let list = win
        .spawn((
            MemberList { label },
            ShapeEditorScrollBody,
            Node {
                width: Val::Percent(100.),
                max_height: Val::Px((max_h - 310.).clamp(95., 340.)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(8.),
                overflow: Overflow::scroll_y(),
                ..default()
            },
            ScrollPosition::default(),
        ))
        .with_children(build)
        .id();
    win.spawn(Node {
        column_gap: Val::Px(8.),
        flex_shrink: 0.,
        ..default()
    })
    .with_children(|buttons| {
        for &(label, add) in actions {
            UiButton::outline(label)
                .on_click(move |cmds| {
                    cmds.entity(list).with_children(add);
                    cmds.entity(list)
                        .entry::<ScrollPosition>()
                        .and_modify(|mut scroll| scroll.y = 1_000_000.);
                })
                .spawn(buttons, env);
        }
    });
}

#[derive(SystemParam)]
pub(super) struct Draft<'w, 's> {
    list: Query<'w, 's, (&'static MemberList, Option<&'static Children>)>,
    rows: Query<'w, 's, &'static MemberInputs>,
    inputs: Query<'w, 's, &'static ImeInputBox>,
}

impl Draft<'_, '_> {
    pub fn read(&self, shape: &CanvasShape) -> Result<Option<CanvasShape>, String> {
        let Ok((list, children)) = self.list.single() else {
            return Ok(None);
        };
        let read = |e| {
            self.inputs
                .get(e)
                .map(|b| b.value.trim().to_string())
                .map_err(|_| "Missing input".to_owned())
        };
        let mut draft = shape.clone();
        draft.label = read(list.label)?.replace(['\n', '\r'], " ");
        if draft.label.is_empty() {
            draft.label = shape.id.clone();
        }
        match &mut draft.kind {
            ShapeKind::Basic(_) | ShapeKind::Text(_) => return Ok(None),
            ShapeKind::Class(c) => c.members.clear(),
            ShapeKind::SqlTable(t) => t.columns.clear(),
        }
        let mut names = std::collections::HashSet::new();
        for (i, e) in children.into_iter().flat_map(|c| c.iter()).enumerate() {
            let number = i + 1;
            let row = self
                .rows
                .get(e)
                .map_err(|_| format!("Row {number}: missing inputs."))?;
            let (a, b) = match *row {
                MemberInputs::Field(a, b)
                | MemberInputs::Method(a, b)
                | MemberInputs::Column(a, b, _) => (a, b),
            };
            let name = read(a)?;
            let ty = read(b)?;
            if name.is_empty() || name.contains(['\r', '\n']) || ty.contains(['\r', '\n']) {
                return Err(format!(
                    "Row {number}: enter a name and use one line per value."
                ));
            }
            if !names.insert(name.clone()) {
                return Err(format!("Row {number}: duplicate name or signature."));
            }
            match (&mut draft.kind, row) {
                (ShapeKind::Class(c), MemberInputs::Field(..) | MemberInputs::Method(..)) => {
                    c.members.push(super::class::read(
                        name,
                        ty,
                        matches!(row, MemberInputs::Method(..)),
                        number,
                    )?)
                }
                (ShapeKind::SqlTable(t), MemberInputs::Column(_, _, constraint)) => t.columns.push(
                    super::sql_table::read(name, ty, read(*constraint)?, number)?,
                ),
                _ => return Err("Editor does not match shape.".into()),
            }
        }
        Ok(Some(draft))
    }
}
