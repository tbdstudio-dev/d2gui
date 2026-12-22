use super::members::{self, MemberInputs, input, spawn_row};
use crate::canvas::shape::{SqlColumn, SqlTable};
use bevy::prelude::*;
use vut::VutEnvironment;
fn row(parent: &mut ChildSpawnerCommands, m: &SqlColumn) {
    spawn_row(parent, |row| {
        MemberInputs::Column(
            input(row, &m.name, 26.),
            input(row, &m.ty, 38.),
            input(row, m.constraint.as_deref().unwrap_or_default(), 26.),
        )
    })
}
pub(super) fn spawn(
    win: &mut ChildSpawnerCommands,
    env: &VutEnvironment,
    label: &str,
    t: &SqlTable,
    h: f32,
) {
    members::spawn(
        win,
        env,
        label,
        h,
        "Table name",
        "Column name / SQL type / Constraint (primary-key, foreign-key, unique or blank)",
        |rows| {
            for m in &t.columns {
                row(rows, m);
            }
        },
        &[("+ Column", |p| row(p, &default()))],
    )
}
pub(super) fn read(
    name: String,
    ty: String,
    constraint: String,
    number: usize,
) -> Result<SqlColumn, String> {
    if !constraint
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "-_ [],".contains(c))
    {
        return Err(format!("Row {number}: invalid constraint."));
    }
    Ok(SqlColumn {
        name,
        ty,
        constraint: (!constraint.is_empty()).then_some(constraint),
    })
}
