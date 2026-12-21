use bevy::prelude::*;

use crate::config::WorldConfig;
use crate::inventory::Inventory;
use crate::layers;
use crate::menu::GameState;
use crate::player::Player;
use crate::terrain;

pub const CARROT_GROW_SECONDS: f32 = 12.0;
pub const CARROT_HARVEST_RADIUS: f32 = 70.0;

const PLANTS_PER_PLOT: usize = 4;

pub struct FarmPlugin;

impl Plugin for FarmPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, update_farm.run_if(in_state(GameState::Playing)));
    }
}

#[derive(Component)]
pub struct FarmPlot;

/// Состояние одного растения. growth измеряется в секундах до полного созревания.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct CarrotPlant {
    pub growth: f32,
    pub ripe: bool,
}

impl CarrotPlant {
    pub fn new(growth: f32) -> Self {
        let growth = growth.clamp(0.0, CARROT_GROW_SECONDS);
        Self {
            growth,
            ripe: growth >= CARROT_GROW_SECONDS,
        }
    }

    pub fn growth_fraction(&self) -> f32 {
        (self.growth / CARROT_GROW_SECONDS).clamp(0.0, 1.0)
    }

    pub fn tick(&mut self, delta_seconds: f32) {
        if self.ripe {
            return;
        }
        self.growth = (self.growth + delta_seconds).min(CARROT_GROW_SECONDS);
        self.ripe = self.growth >= CARROT_GROW_SECONDS;
    }

    /// Возвращает true только при первом сборе спелого растения.
    pub fn harvest(&mut self) -> bool {
        if !self.ripe {
            return false;
        }
        self.ripe = false;
        self.growth = 0.0;
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FarmPlotSpec {
    pub x: f32,
    pub width: f32,
    pub plants: usize,
}

/// Грядки стоят на земле вдали от spawn, бочки и первого яблочного дерева.
pub fn farm_plot_specs(_config: &WorldConfig) -> Vec<FarmPlotSpec> {
    [-420.0, -250.0, 380.0]
        .into_iter()
        .map(|x| FarmPlotSpec {
            x,
            width: 150.0,
            plants: PLANTS_PER_PLOT,
        })
        .collect()
}

pub fn in_harvest_range(player: Vec2, carrot: Vec2) -> bool {
    player.distance(carrot) <= CARROT_HARVEST_RADIUS
}

fn carrot_size(growth_fraction: f32) -> Vec2 {
    Vec2::new(30.0, 18.0 + 58.0 * growth_fraction)
}

pub fn spawn_farm(
    commands: &mut Commands,
    asset_server: &AssetServer,
    config: &WorldConfig,
    level_root: Entity,
) {
    let soil = asset_server.load("farm/soil.png");
    let carrot = asset_server.load("farm/carrot.png");

    for (plot_index, spec) in farm_plot_specs(config).into_iter().enumerate() {
        let plot = commands
            .spawn((
                FarmPlot,
                Sprite {
                    image: soil.clone(),
                    custom_size: Some(Vec2::new(spec.width, 40.0)),
                    ..default()
                },
                Transform::from_xyz(
                    spec.x,
                    terrain::terrain_height(config, spec.x) + 20.0,
                    layers::FARM,
                ),
                Visibility::default(),
                InheritedVisibility::default(),
                ViewVisibility::default(),
                ChildOf(level_root),
            ))
            .id();

        for plant_index in 0..spec.plants {
            let x =
                -spec.width / 2.0 + (plant_index as f32 + 0.5) * spec.width / spec.plants as f32;
            // Первые два растения уже спелые, остальные демонстрируют рост и отрастание.
            let initial_growth = if plot_index == 0 && plant_index < 2 {
                CARROT_GROW_SECONDS
            } else {
                (plant_index as f32 * 3.0 + plot_index as f32 * 1.5).min(CARROT_GROW_SECONDS)
            };
            let plant = CarrotPlant::new(initial_growth);
            commands.spawn((
                plant,
                Sprite {
                    image: carrot.clone(),
                    custom_size: Some(carrot_size(plant.growth_fraction())),
                    ..default()
                },
                Transform::from_xyz(x, 42.0, layers::CARROT - layers::FARM),
                Visibility::default(),
                InheritedVisibility::default(),
                ViewVisibility::default(),
                ChildOf(plot),
            ));
        }
    }
}

fn update_farm(
    time: Res<Time>,
    player_query: Query<&GlobalTransform, (With<Player>, Without<CarrotPlant>)>,
    mut plant_query: Query<(&mut CarrotPlant, &GlobalTransform, &mut Sprite), Without<Player>>,
    mut inventory: ResMut<Inventory>,
) {
    let player_position = player_query
        .single()
        .ok()
        .map(|transform| transform.translation().truncate());

    for (mut plant, transform, mut sprite) in &mut plant_query {
        plant.tick(time.delta_secs());
        sprite.custom_size = Some(carrot_size(plant.growth_fraction()));

        let can_harvest = player_position
            .is_some_and(|position| in_harvest_range(position, transform.translation().truncate()));
        if can_harvest && plant.harvest() {
            inventory.collect_carrot();
        }
    }
}
