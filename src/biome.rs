use bevy::prelude::*;

use crate::config::WorldConfig;
use crate::layers;
use crate::menu::GameState;
use crate::terrain::{self, SimpleRng};

pub struct BiomePlugin;

impl Plugin for BiomePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (move_satellites, animate_river).run_if(in_state(GameState::Playing)),
        );
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerrainBiome {
    Meadow,
    Forest,
    Alpine,
    Snow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtmosphereLayer {
    Underground,
    Troposphere,
    Stratosphere,
    Mesosphere,
    Thermosphere,
    Exosphere,
    Orbit,
}

/// Биом поверхности по высоте над стартовой линией травы.
pub fn terrain_biome(relative_height: f32) -> TerrainBiome {
    if relative_height < 100.0 {
        TerrainBiome::Meadow
    } else if relative_height < 240.0 {
        TerrainBiome::Forest
    } else if relative_height < 400.0 {
        TerrainBiome::Alpine
    } else {
        TerrainBiome::Snow
    }
}

/// Слои атмосферы. Подземелье — отдельный слой ниже поверхности.
pub fn atmosphere_layer(relative_height: f32) -> AtmosphereLayer {
    if relative_height < -40.0 {
        AtmosphereLayer::Underground
    } else if relative_height < 600.0 {
        AtmosphereLayer::Troposphere
    } else if relative_height < 1200.0 {
        AtmosphereLayer::Stratosphere
    } else if relative_height < 1800.0 {
        AtmosphereLayer::Mesosphere
    } else if relative_height < 2200.0 {
        AtmosphereLayer::Thermosphere
    } else if relative_height < 2600.0 {
        AtmosphereLayer::Exosphere
    } else {
        AtmosphereLayer::Orbit
    }
}

fn mix_color(a: Color, b: Color, factor: f32) -> Color {
    let a = a.to_srgba();
    let b = b.to_srgba();
    let t = factor.clamp(0.0, 1.0);
    Color::srgba(
        a.red + (b.red - a.red) * t,
        a.green + (b.green - a.green) * t,
        a.blue + (b.blue - a.blue) * t,
        a.alpha + (b.alpha - a.alpha) * t,
    )
}

/// Цвет неба меняется с высотой камеры, а под землёй всегда темнота.
pub fn atmosphere_color(relative_height: f32, base: Color) -> Color {
    if relative_height < -40.0 {
        return Color::srgb(0.07, 0.045, 0.035);
    }

    let (target, start, end, strength) = match atmosphere_layer(relative_height) {
        AtmosphereLayer::Underground => return Color::srgb(0.07, 0.045, 0.035),
        AtmosphereLayer::Troposphere => return base,
        AtmosphereLayer::Stratosphere => (Color::srgb(0.24, 0.40, 0.66), 600.0, 1200.0, 0.65),
        AtmosphereLayer::Mesosphere => (Color::srgb(0.08, 0.12, 0.28), 1200.0, 1800.0, 0.85),
        AtmosphereLayer::Thermosphere => (Color::srgb(0.025, 0.035, 0.10), 1800.0, 2200.0, 0.92),
        AtmosphereLayer::Exosphere => (Color::srgb(0.008, 0.012, 0.035), 2200.0, 2600.0, 0.97),
        AtmosphereLayer::Orbit => return Color::srgb(0.002, 0.003, 0.012),
    };
    let t = ((relative_height - start) / (end - start)).clamp(0.0, 1.0);
    mix_color(base, target, strength * (0.35 + 0.65 * t))
}

/// На большой высоте звёзды видны даже днём.
pub fn atmosphere_star_visibility(relative_height: f32) -> f32 {
    ((relative_height - 600.0) / 1200.0).clamp(0.0, 1.0)
}

/// Деревья, козы и снежные скалы живут на реальном рельефе.
pub fn spawn_decorations(
    commands: &mut Commands,
    asset_server: &AssetServer,
    config: &WorldConfig,
    level_root: Entity,
) {
    let mut rng = SimpleRng::new(config.seed);

    for i in -9..=9 {
        let x = i as f32 * 400.0 + rng.range(-35.0, 35.0);
        if x.abs() < 1200.0 || x > config.half_width() - 120.0 {
            continue;
        }

        let relative_height = terrain::relative_height(x);
        let biome = terrain_biome(relative_height);
        let y = terrain::terrain_height(config, x);

        match biome {
            TerrainBiome::Meadow => {}
            TerrainBiome::Forest => {
                commands.spawn((
                    Sprite {
                        image: asset_server.load("biomes/pine.png"),
                        custom_size: Some(Vec2::new(48.0, 64.0)),
                        ..default()
                    },
                    Transform::from_xyz(x, y + 32.0, layers::BIOME_DECOR),
                    terrain::visibility_bundle(),
                    ChildOf(level_root),
                ));
            }
            TerrainBiome::Alpine | TerrainBiome::Snow => {
                commands.spawn((
                    Sprite {
                        image: asset_server.load("biomes/snow_rock.png"),
                        custom_size: Some(Vec2::new(64.0, 48.0)),
                        ..default()
                    },
                    Transform::from_xyz(x, y + 24.0, layers::BIOME_DECOR),
                    terrain::visibility_bundle(),
                    ChildOf(level_root),
                ));
                if biome == TerrainBiome::Alpine {
                    commands.spawn((
                        Sprite {
                            image: asset_server.load("biomes/goat.png"),
                            custom_size: Some(Vec2::new(48.0, 32.0)),
                            ..default()
                        },
                        Transform::from_xyz(x + 80.0, y + 16.0, layers::BIOME_DECOR + 0.01),
                        terrain::visibility_bundle(),
                        ChildOf(level_root),
                    ));
                }
            }
        }
    }
}

#[derive(Component)]
pub struct Satellite {
    speed: f32,
}

/// Спутники существуют в верхних слоях мира и готовы к будущим полётам.
pub fn spawn_satellites(
    commands: &mut Commands,
    asset_server: &AssetServer,
    config: &WorldConfig,
    level_root: Entity,
) {
    for (index, (x, altitude)) in [(-1400.0, 1400.0), (200.0, 1800.0), (1600.0, 2200.0)]
        .into_iter()
        .enumerate()
    {
        commands.spawn((
            Satellite {
                speed: 18.0 + index as f32 * 7.0,
            },
            Sprite {
                image: asset_server.load("biomes/satellite.png"),
                custom_size: Some(Vec2::new(64.0, 32.0)),
                ..default()
            },
            Transform::from_xyz(x, config.ground_y() + altitude, layers::SATELLITE),
            terrain::visibility_bundle(),
            ChildOf(level_root),
        ));
    }
}

fn move_satellites(
    time: Res<Time>,
    config: Res<WorldConfig>,
    mut query: Query<(&Satellite, &mut Transform)>,
) {
    let limit = config.half_width() + 120.0;
    for (satellite, mut transform) in &mut query {
        transform.translation.x += satellite.speed * time.delta_secs();
        if transform.translation.x > limit {
            transform.translation.x = -limit;
        }
    }
}

fn animate_river(time: Res<Time>, mut query: Query<&mut Sprite, With<terrain::River>>) {
    let phase = time.elapsed_secs() * 1.7;
    for mut sprite in &mut query {
        sprite.color = Color::srgba(0.25, 0.55, 0.85, 0.62 + 0.08 * phase.sin());
    }
}
