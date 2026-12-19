use bevy::prelude::*;
use vut::VutEnvironment;

use crate::canvas::{CanvasDirection, D2Direction};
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
                    commands.queue(move |world: &mut World| {
                        let mut dir_q = world.query::<(Entity, &CanvasDirection)>();
                        if let Some((entity, _)) = dir_q.iter(world).next() {
                            world
                                .entity_mut(entity)
                                .insert(CanvasDirection { direction: dir });
                        } else {
                            world.spawn(CanvasDirection { direction: dir });
                        }

                        let mut label_q =
                            world.query_filtered::<&mut Text, With<ToolbarDirectionLabel>>();
                        if let Some(mut text) = label_q.iter_mut(world).next() {
                            text.0 = dir.as_d2().to_string();
                        }
                    });
                });
            }
        },
    );
}
