use bevy::prelude::*;

use crate::audio::{AudioSettings, GameAudio, GameSound, play_game_sound};
use crate::biomes::BiomeMap;
use crate::config::WorldConfig;
use crate::inventory::Inventory;
use crate::layers;
use crate::movement::Riding;
use crate::player::Player;
use crate::progression::ExperienceEvent;
use crate::season::{Season, Weather};
use crate::terrain;
use crate::vertical_farm::{self, CropHarvested, CropKind, PlotSupport, WaterLevel};

pub const CARROT_GROW_SECONDS: f32 = 12.0;
pub const CARROT_HARVEST_RADIUS: f32 = 70.0;

const PLANTS_PER_PLOT: usize = 4;

pub struct FarmPlugin;

impl Plugin for FarmPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, update_farm.run_if(crate::menu::gameplay_active));
    }
}

#[derive(Component)]
pub struct FarmPlot;

/// Сохраняем старое имя для существенных систем и тестов.
pub type CarrotPlant = vertical_farm::Crop;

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
                PlotSupport::Ground,
                WaterLevel::default(),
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
                    custom_size: Some(vertical_farm::crop_size(
                        plant.kind,
                        plant.growth_fraction(),
                    )),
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

    // Опора имеет начало в основании стены: лиана растёт вверх от неё.
    let support = commands
        .spawn((
            PlotSupport::Wall,
            WaterLevel::default(),
            Transform::from_xyz(700.0, terrain::terrain_height(config, 700.0), layers::FARM),
            Visibility::default(),
            InheritedVisibility::default(),
            ViewVisibility::default(),
            ChildOf(level_root),
        ))
        .id();
    commands.entity(support).with_children(|parent| {
        parent.spawn((
            Sprite::from_color(Color::srgb(0.28, 0.18, 0.10), Vec2::new(12.0, 180.0)),
            Transform::from_xyz(0.0, 90.0, 0.0),
            Visibility::default(),
            InheritedVisibility::default(),
            ViewVisibility::default(),
        ));
    });
    vertical_farm::spawn_vertical_crop(
        commands,
        asset_server,
        support,
        CropKind::Grape,
        CARROT_GROW_SECONDS * 0.5,
    );
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)] // Query включает визуал, опору и состояние культуры.
fn update_farm(
    mut commands: Commands,
    time: Res<Time>,
    season: Res<Season>,
    weather: Res<Weather>,
    config: Res<WorldConfig>,
    biome_map: Res<BiomeMap>,
    player_query: Query<(&GlobalTransform, Has<Riding>), (With<Player>, Without<CarrotPlant>)>,
    mut plant_query: Query<
        (
            Entity,
            &mut CarrotPlant,
            &GlobalTransform,
            &mut Sprite,
            &mut Transform,
            &ChildOf,
        ),
        Without<Player>,
    >,
    plot_query: Query<(&PlotSupport, &WaterLevel)>,
    mut inventory: ResMut<Inventory>,
    mut harvested: MessageWriter<CropHarvested>,
    mut xp_events: MessageWriter<ExperienceEvent>,
    audio: Res<GameAudio>,
    settings: Res<AudioSettings>,
) {
    let player_position = player_query.single().ok().and_then(|(transform, riding)| {
        if riding {
            None
        } else {
            Some(transform.translation().truncate())
        }
    });

    for (entity, mut plant, transform, mut sprite, mut local_transform, child_of) in
        &mut plant_query
    {
        let (support, water) = plot_query
            .get(child_of.parent())
            .map(|(support, water)| (*support, *water))
            .unwrap_or((PlotSupport::Ground, WaterLevel::default()));
        let biome = biome_map.biome_at(transform.translation().truncate(), &config);
        let growth = vertical_farm::growth_multiplier(*season, *weather, support, &water)
            * biome.crop_growth_multiplier();
        plant.tick(time.delta_secs() * growth);

        let size = vertical_farm::crop_size(plant.kind, plant.growth_fraction());
        sprite.custom_size = Some(size);
        if support == PlotSupport::Wall {
            // Вертикальная культура растёт вверх от основания опоры.
            local_transform.translation.y = size.y / 2.0;
        }

        let can_harvest = player_position
            .is_some_and(|position| in_harvest_range(position, transform.translation().truncate()));
        if can_harvest && plant.harvest() {
            let kind = plant.kind;
            for _ in 0..biome.crop_yield(1) {
                match kind {
                    CropKind::Carrot => inventory.collect_carrot(),
                    CropKind::Grape => inventory.collect_grapes(),
                }
            }
            harvested.write(CropHarvested { entity, kind });
            xp_events.write(ExperienceEvent {
                amount: if kind == CropKind::Grape { 6 } else { 4 },
            });
            play_game_sound(&mut commands, &audio, &settings, GameSound::Pickup);
        }
    }
}
