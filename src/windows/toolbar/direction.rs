use bevy::prelude::*;
use vut::VutEnvironment;

use crate::canvas::D2Direction;
use crate::ui::dropdown::{spawn_dropdown, spawn_dropdown_option};

#[derive(Component)]
pub struct ToolbarDirectionLabel;

pub fn spawn_direction_control(row: &mut ChildSpawnerCommands, env: &VutEnvironment) {
    let directions = [
        D2Direction::Down,
        D2Direction::Right,
        D2Direction::Up,
        D2Direction::Left,
    ];

    spawn_dropdown(
        row,
        env,
        "down",
        78.0,
        110.0,
        None,
        ToolbarDirectionLabel,
        move |menu| {
            for dir in directions {
                spawn_dropdown_option(menu, dir.as_d2(), move |commands| {
                    commands.queue(crate::canvas::action::CanvasAction::Direction(dir));
                });
            }
        },
    );
}
