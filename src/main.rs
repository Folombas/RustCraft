use bevy::asset::AssetPlugin;
use bevy::prelude::*;
use bevy::window::{MonitorSelection, WindowMode, WindowPlugin};
use bevy_ecs_tilemap::prelude::*;

mod achievements;
mod animation;
mod audio;
mod background;
mod biome;
mod biomes;
mod camera;
mod cider;
mod config;
mod energy;
mod farm;
mod fishing;
mod game_ui;
mod harvest;
mod horse;
mod inventory;
mod layers;
mod menu;
mod movement;
mod orchard;
mod pause_menu;
mod pet;
mod physics;
mod player;
mod progression;
mod robot;
mod season;
mod shadows;
mod sky;
mod swamp_enemies;
mod terrain;
mod tools;
mod vertical_farm;
mod vodyanoy_boss;
mod world;

#[cfg(test)]
mod tests;

fn main() {
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(ImagePlugin::default_nearest())
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "RustCraft".into(),
                        mode: WindowMode::BorderlessFullscreen(MonitorSelection::Primary),
                        resizable: true,
                        ..default()
                    }),
                    ..default()
                })
                .set(AssetPlugin {
                    file_path: concat!(env!("CARGO_MANIFEST_DIR"), "/assets").to_string(),
                    ..default()
                }),
        )
        .insert_resource(ClearColor(Color::srgb(0.53, 0.81, 0.92)))
        .insert_resource(config::WorldConfig::default())
        .init_resource::<inventory::Inventory>()
        .add_plugins(audio::AudioPlugin)
        .add_plugins(TilemapPlugin)
        .add_plugins(animation::AnimationPlugin)
        .add_plugins(camera::CameraPlugin)
        .add_plugins(background::BackgroundPlugin)
        .add_plugins(menu::MenuPlugin)
        .add_plugins(pause_menu::PauseMenuPlugin)
        .add_plugins(progression::ProgressionPlugin)
        .add_plugins(energy::EnergyPlugin)
        .add_plugins(season::SeasonPlugin)
        .add_plugins(player::PlayerPlugin)
        .add_plugins(pet::PetPlugin)
        .add_plugins(robot::RobotPlugin)
        .add_plugins(world::WorldPlugin)
        .add_plugins(biomes::WorldBiomesPlugin)
        .add_plugins(swamp_enemies::SwampEnemiesPlugin)
        .add_plugins(vodyanoy_boss::VodyanoyBossPlugin)
        .add_plugins(fishing::FishingPlugin)
        .add_plugins(horse::HorsePlugin)
        .add_plugins(biome::BiomePlugin)
        .add_plugins(vertical_farm::VerticalFarmPlugin)
        .add_plugins(achievements::AchievementsPlugin)
        .add_plugins(farm::FarmPlugin)
        .add_plugins(orchard::OrchardPlugin)
        .add_plugins(cider::CiderPlugin)
        .add_plugins(game_ui::GameUiPlugin)
        .add_plugins(tools::ToolPlugin)
        .add_plugins(harvest::HarvestPlugin)
        .add_plugins(physics::PhysicsPlugin)
        .add_plugins(sky::SkyPlugin)
        .add_plugins(shadows::ShadowsPlugin)
        .run();
}
