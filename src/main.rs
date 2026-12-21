use bevy::prelude::*;
use bevy::window::{MonitorSelection, WindowMode, WindowPlugin};
use bevy_ecs_tilemap::prelude::*;

mod config;
mod layers;
mod menu;
mod physics;
mod player;
mod sky;
mod world;

#[cfg(test)]
mod tests;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "RustCraft".into(),
                mode: WindowMode::BorderlessFullscreen(MonitorSelection::Primary),
                resizable: true,
                ..default()
            }),
            ..default()
        }))
        .insert_resource(ClearColor(Color::srgb(0.53, 0.81, 0.92)))
        .insert_resource(config::WorldConfig::default())
        .add_plugins(TilemapPlugin)
        .add_plugins(menu::MenuPlugin)
        .add_plugins(player::PlayerPlugin)
        .add_plugins(world::WorldPlugin)
        .add_plugins(physics::PhysicsPlugin)
        .add_plugins(sky::SkyPlugin)
        .add_systems(Startup, setup_camera)
        .run();
}

fn setup_camera(mut commands: Commands) {
    commands.spawn(Camera2d);
}
