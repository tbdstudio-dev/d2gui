use super::members::{self, MemberInputs, input, spawn_row};
use crate::canvas::shape::{ClassField, ClassMember, ClassMethod, UmlClass};
use bevy::prelude::*;
use vut::VutEnvironment;
use vut::{BodyText, Widget};
fn row(parent: &mut ChildSpawnerCommands, m: &ClassMember) {
    spawn_row(parent, |row| {
        let (name, ty) = m.parts();
        let tag = match m {
            ClassMember::Field(_) => "Field",
            ClassMember::Method(_) => "Method",
        };
        row.spawn(Node {
            width: Val::Px(68.),
            flex_shrink: 0.,
            ..default()
        })
        .with_children(|p| {
            BodyText::muted(tag).spawn(p, &VutEnvironment::default());
        });
        let a = input(row, name, 46.);
        let b = input(row, ty, 32.);
        match m {
            ClassMember::Field(_) => MemberInputs::Field(a, b),
            ClassMember::Method(_) => MemberInputs::Method(a, b),
        }
    })
}
pub(super) fn spawn(
    win: &mut ChildSpawnerCommands,
    env: &VutEnvironment,
    label: &str,
    c: &UmlClass,
    h: f32,
) {
    members::spawn(
        win,
        env,
        label,
        h,
        "Class name",
        "Field name or method signature / Type or return value",
        |rows| {
            for m in &c.members {
                row(rows, m);
            }
        },
        &[
            ("+ Field", |p| row(p, &ClassMember::Field(default()))),
            ("+ Method", |p| {
                row(
                    p,
                    &ClassMember::Method(ClassMethod {
                        signature: "method()".into(),
                        ..default()
                    }),
                )
            }),
        ],
    )
}
pub(super) fn read(
    name: String,
    ty: String,
    method: bool,
    number: usize,
) -> Result<ClassMember, String> {
    if method {
        if !(name.contains('(') && name.ends_with(')')) {
            return Err(format!(
                "Row {number}: include parentheses, e.g. method(a uint64)."
            ));
        }
        Ok(ClassMember::Method(ClassMethod {
            signature: name,
            return_type: ty,
        }))
    } else {
        if name.contains('(') {
            return Err(format!("Row {number}: use + Method for a signature."));
        }
        Ok(ClassMember::Field(ClassField { name, ty }))
    }
}
