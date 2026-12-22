use super::ShapeEditorScrollBody;
use crate::{
    canvas::{CanvasShape, shape::Member},
    ime_input::{ImeInputBox, spawn_ime_input},
};
use bevy::{ecs::system::SystemParam, prelude::*};
use vut::{BodyText, UiButton, VutEnvironment, Widget};

#[derive(Component)]
struct MemberList {
    label: Entity,
}

#[derive(Component)]
struct MemberInputs {
    name: Entity,
    ty: Entity,
    constraint: Option<Entity>,
    method: bool,
}

fn input(row: &mut ChildSpawnerCommands, value: &str, width: f32) -> Entity {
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

fn spawn_row(parent: &mut ChildSpawnerCommands, sql: bool, member: &Member, method: bool) {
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
        if !sql {
            row.spawn(Node {
                width: Val::Px(68.),
                flex_shrink: 0.,
                ..default()
            })
            .with_children(|tag| {
                BodyText::muted(if method { "Method" } else { "Field" }).spawn(tag, &env);
            });
        }
        let name = input(row, &member.name, if sql { 26. } else { 46. });
        let ty = input(row, &member.ty, if sql { 38. } else { 32. });
        let constraint = sql.then(|| input(row, &member.constraint, 26.));
        UiButton::ghost("×")
            .on_click(move |cmds| {
                cmds.entity(id).try_despawn();
            })
            .spawn(row, &env);
        row.commands().entity(id).insert(MemberInputs {
            name,
            ty,
            constraint,
            method,
        });
    });
}

pub(super) fn spawn(
    win: &mut ChildSpawnerCommands,
    env: &VutEnvironment,
    shape: &CanvasShape,
    max_h: f32,
) {
    let sql = shape.kind != "class";
    BodyText::muted(if sql { "Table name" } else { "Class name" }).spawn(win, env);
    let label = spawn_ime_input(win, &shape.label);
    BodyText::muted(if sql {
        "Column name / SQL type / Constraint (primary-key, foreign-key, unique or blank)"
    } else {
        "Field name or method signature / Type or return value"
    })
    .spawn(win, env);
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
        .with_children(|rows| {
            for m in &shape.members {
                spawn_row(rows, sql, m, !sql && m.name.contains('('));
            }
        })
        .id();
    win.spawn(Node {
        column_gap: Val::Px(8.),
        flex_shrink: 0.,
        ..default()
    })
    .with_children(|buttons| {
        let mut add = |label: &'static str, method: bool| {
            UiButton::outline(label)
                .on_click(move |cmds| {
                    cmds.entity(list).with_children(|rows| {
                        let mut m = Member::default();
                        if method {
                            m.name = "method()".into();
                        }
                        spawn_row(rows, sql, &m, method);
                    });
                    cmds.entity(list)
                        .entry::<ScrollPosition>()
                        .and_modify(|mut scroll| scroll.y = 1_000_000.);
                })
                .spawn(buttons, env);
        };
        if sql {
            add("+ Column", false);
        } else {
            add("+ Field", false);
            add("+ Method", true);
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
        draft.members.clear();
        for e in children.into_iter().flat_map(|c| c.iter()) {
            let Ok(row) = self.rows.get(e) else {
                continue;
            };
            let member = Member {
                name: read(row.name)?,
                ty: read(row.ty)?,
                constraint: row.constraint.map(read).transpose()?.unwrap_or_default(),
            };
            let number = draft.members.len() + 1;
            if member.name.is_empty()
                || member.name.contains(['\r', '\n'])
                || member.ty.contains(['\r', '\n'])
            {
                return Err(format!(
                    "Row {number}: enter a name and use one line per value."
                ));
            }
            if row.method && !(member.name.contains('(') && member.name.ends_with(')')) {
                return Err(format!(
                    "Row {number}: include parentheses, e.g. method(a uint64)."
                ));
            }
            if !member
                .constraint
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_ [],".contains(c))
            {
                return Err(format!("Row {number}: invalid constraint."));
            }
            if draft.members.iter().any(|m| m.name == member.name) {
                return Err(format!("Row {number}: duplicate name or signature."));
            }
            draft.members.push(member);
        }
        Ok(Some(draft))
    }
}
