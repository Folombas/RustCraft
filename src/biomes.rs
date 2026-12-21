use avian2d::prelude::*;
use bevy::prelude::*;
use bevy_ecs_tilemap::prelude::*;

use crate::audio::{AudioSettings, GameAudio, GameSound, play_game_sound};
use crate::biome::{self, TerrainBiome};
use crate::config::WorldConfig;
use crate::layers;
use crate::movement::Mover;
use crate::player::Player;
use crate::terrain;

pub struct WorldBiomesPlugin;

impl Plugin for WorldBiomesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<BiomeMap>()
            .add_message::<BiomeChanged>()
            .add_systems(OnEnter(crate::menu::GameState::Playing), reset_biome_map)
            .add_systems(
                Update,
                (
                    update_player_biome,
                    apply_biome_physics,
                    play_biome_ambience,
                )
                    .chain()
                    .run_if(crate::menu::gameplay_active),
            );
    }
}

/// Региональный биом мира. Высотные биомы остаются в старом `biome.rs`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Biome {
    #[default]
    Meadow,
    Forest,
    Swamp,
    Lake,
    Cave,
    Alpine,
    Snow,
}

impl Biome {
    pub fn speed_multiplier(self) -> f32 {
        match self {
            Self::Swamp => 0.65,
            Self::Lake => 0.90,
            Self::Cave => 0.85,
            Self::Forest => 1.05,
            _ => 1.0,
        }
    }

    pub fn traction_multiplier(self) -> f32 {
        match self {
            Self::Swamp => 0.45,
            Self::Lake => 0.80,
            Self::Cave => 0.90,
            _ => 1.0,
        }
    }

    pub fn crop_growth_multiplier(self) -> f32 {
        match self {
            Self::Forest => 1.20,
            Self::Swamp => 0.65,
            Self::Lake => 0.80,
            Self::Cave => 0.50,
            _ => 1.0,
        }
    }

    /// Лес даёт дополнительный урожай, болото снижает его из-за потерь.
    pub fn crop_yield(self, amount: u32) -> u32 {
        match self {
            Self::Forest => amount.saturating_add(1),
            Self::Swamp => amount.saturating_sub(1).max(1),
            _ => amount,
        }
    }

    pub fn light_multiplier(self) -> f32 {
        match self {
            Self::Swamp => 0.65,
            Self::Lake => 1.10,
            Self::Cave => 0.35,
            _ => 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiomeRegion {
    pub kind: Biome,
    pub min_x: f32,
    pub max_x: f32,
}

impl BiomeRegion {
    pub const fn new(kind: Biome, min_x: f32, max_x: f32) -> Self {
        Self { kind, min_x, max_x }
    }

    pub fn contains_x(self, x: f32) -> bool {
        x >= self.min_x && x <= self.max_x
    }
}

/// Карта регионов и текущий биом игрока. Данные вынесены из систем.
#[derive(Resource, Debug, Clone)]
pub struct BiomeMap {
    pub regions: Vec<BiomeRegion>,
    pub current: Biome,
}

impl Default for BiomeMap {
    fn default() -> Self {
        Self {
            regions: vec![
                BiomeRegion::new(Biome::Swamp, 1200.0, 1900.0),
                BiomeRegion::new(Biome::Swamp, 1900.0, 2200.0),
                BiomeRegion::new(Biome::Lake, 2200.0, 2800.0),
            ],
            current: Biome::Meadow,
        }
    }
}

impl BiomeMap {
    /// Вид сбоку: регионы действуют у поверхности, подземелье всегда Cave.
    pub fn biome_at(&self, position: Vec2, config: &WorldConfig) -> Biome {
        if position.y < config.ground_y() - 120.0 {
            return Biome::Cave;
        }
        if position.y <= config.ground_y() + 180.0
            && let Some(region) = self
                .regions
                .iter()
                .find(|region| region.contains_x(position.x))
        {
            return region.kind;
        }
        match biome::terrain_biome(terrain::relative_height(position.x)) {
            TerrainBiome::Meadow => Biome::Meadow,
            TerrainBiome::Forest => Biome::Forest,
            TerrainBiome::Alpine => Biome::Alpine,
            TerrainBiome::Snow => Biome::Snow,
        }
    }
}

#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct BiomeChanged {
    pub from: Biome,
    pub to: Biome,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaterKind {
    Swamp,
    Lake,
    River,
}

/// Водный датчик и зона заброса. Радиус используется как запасной вариант без событий.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct WaterBody {
    pub kind: WaterKind,
    pub radius: f32,
}

fn reset_biome_map(mut map: ResMut<BiomeMap>) {
    map.current = Biome::Meadow;
}

fn update_player_biome(
    player_query: Query<&Transform, With<Player>>,
    config: Res<WorldConfig>,
    mut map: ResMut<BiomeMap>,
    mut changed: MessageWriter<BiomeChanged>,
) {
    let Ok(transform) = player_query.single() else {
        return;
    };
    let next = map.biome_at(transform.translation.truncate(), &config);
    if next != map.current {
        changed.write(BiomeChanged {
            from: map.current,
            to: next,
        });
        map.current = next;
    }
}

fn play_biome_ambience(
    mut commands: Commands,
    mut changed: MessageReader<BiomeChanged>,
    audio: Res<GameAudio>,
    settings: Res<AudioSettings>,
) {
    for event in changed.read() {
        let sound = match event.to {
            Biome::Swamp => Some(GameSound::Swamp),
            Biome::Lake => Some(GameSound::Lake),
            _ => None,
        };
        if let Some(sound) = sound {
            play_game_sound(&mut commands, &audio, &settings, sound);
        }
    }
}

fn apply_biome_physics(map: Res<BiomeMap>, mut query: Query<&mut Mover, With<Player>>) {
    let biome = map.current;
    for mut mover in &mut query {
        mover.biome_speed_multiplier = biome.speed_multiplier();
        mover.biome_traction_multiplier = biome.traction_multiplier();
    }
}

fn spawn_water_sensor(
    commands: &mut Commands,
    root: Entity,
    kind: WaterKind,
    center: Vec2,
    size: Vec2,
    radius: f32,
) {
    commands.spawn((
        WaterBody { kind, radius },
        RigidBody::Static,
        Collider::rectangle(size.x, size.y),
        Sensor,
        CollisionEventsEnabled,
        Transform::from_xyz(center.x, center.y, layers::RIVER),
        terrain::visibility_bundle(),
        ChildOf(root),
    ));
}

fn spawn_platform(
    commands: &mut Commands,
    asset_server: &AssetServer,
    root: Entity,
    x: f32,
    y: f32,
) {
    commands.spawn((
        RigidBody::Static,
        Collider::rectangle(180.0, 16.0),
        Sprite {
            image: asset_server.load("tiles/platform.png"),
            custom_size: Some(Vec2::new(180.0, 16.0)),
            ..default()
        },
        Transform::from_xyz(x, y, layers::TILEMAP + 0.02),
        terrain::visibility_bundle(),
        ChildOf(root),
    ));
}

fn spawn_region_tilemap(
    commands: &mut Commands,
    asset_server: &AssetServer,
    root: Entity,
    start_x: f32,
    tiles: u32,
    ground: f32,
    color: Color,
) {
    let map_size = TilemapSize { x: tiles, y: 1 };
    let tilemap_entity = commands.spawn_empty().id();
    let mut storage = TileStorage::empty(map_size);
    for x in 0..tiles {
        let position = TilePos { x, y: 0 };
        let tile = commands
            .spawn(TileBundle {
                position,
                tilemap_id: TilemapId(tilemap_entity),
                color: TileColor(color),
                ..default()
            })
            .id();
        storage.set(&position, tile);
    }
    let tile_size = TilemapTileSize { x: 32.0, y: 32.0 };
    commands.entity(tilemap_entity).insert((
        TilemapBundle {
            grid_size: tile_size.into(),
            size: map_size,
            storage,
            texture: TilemapTexture::Single(asset_server.load("tiles/dirt.png")),
            tile_size,
            transform: Transform::from_xyz(
                start_x + tiles as f32 * 16.0,
                ground + 16.0,
                layers::TILEMAP,
            ),
            anchor: TilemapAnchor::Center,
            ..default()
        },
        ChildOf(root),
    ));
}

/// Болото между фермой и озером, вода, камыши, коряги и платформы.
pub fn spawn_regions(
    commands: &mut Commands,
    asset_server: &AssetServer,
    config: &WorldConfig,
    root: Entity,
) {
    let ground = config.ground_y();
    spawn_region_tilemap(
        commands,
        asset_server,
        root,
        1200.0,
        25,
        ground,
        Color::srgb(0.42, 0.48, 0.30),
    );
    spawn_region_tilemap(
        commands,
        asset_server,
        root,
        2200.0,
        19,
        ground,
        Color::srgb(0.35, 0.42, 0.36),
    );

    for x in [1250.0, 1450.0, 1650.0, 1850.0] {
        let y = terrain::terrain_height(config, x);
        commands.spawn((
            Sprite::from_color(Color::srgb(0.24, 0.28, 0.13), Vec2::new(190.0, 18.0)),
            Transform::from_xyz(x, y + 5.0, layers::BIOME_DECOR),
            terrain::visibility_bundle(),
            ChildOf(root),
        ));
        for offset in [-55.0, 0.0, 55.0] {
            commands.spawn((
                Sprite::from_color(Color::srgb(0.35, 0.48, 0.18), Vec2::new(8.0, 72.0)),
                Transform::from_xyz(x + offset, y + 38.0, layers::BIOME_DECOR + 0.01),
                terrain::visibility_bundle(),
                ChildOf(root),
            ));
        }
    }

    for x in [1400.0, 1750.0] {
        commands.spawn((
            Sprite {
                image: asset_server.load("orchard/tree_oak.png"),
                custom_size: Some(Vec2::new(76.0, 126.0)),
                color: Color::srgb(0.35, 0.30, 0.20),
                ..default()
            },
            Transform::from_xyz(x, terrain::terrain_height(config, x) + 62.0, layers::TREE),
            terrain::visibility_bundle(),
            ChildOf(root),
        ));
    }

    // Озеро за болотом: полупрозрачная вода, дно, водоросли и коряги.
    commands.spawn((
        Sprite::from_color(Color::srgba(0.12, 0.42, 0.62, 0.72), Vec2::new(800.0, 82.0)),
        Transform::from_xyz(2500.0, ground + 41.0, layers::RIVER),
        terrain::visibility_bundle(),
        ChildOf(root),
    ));
    commands.spawn((
        Sprite::from_color(Color::srgb(0.32, 0.28, 0.18), Vec2::new(820.0, 20.0)),
        Transform::from_xyz(2500.0, ground - 8.0, layers::RIVER - 0.01),
        terrain::visibility_bundle(),
        ChildOf(root),
    ));
    for x in [2250.0, 2450.0, 2650.0] {
        commands.spawn((
            Sprite::from_color(Color::srgb(0.18, 0.42, 0.25), Vec2::new(18.0, 58.0)),
            Transform::from_xyz(x, ground + 30.0, layers::RIVER + 0.01),
            terrain::visibility_bundle(),
            ChildOf(root),
        ));
    }
    for x in [2350.0, 2700.0] {
        commands.spawn((
            Sprite::from_color(Color::srgb(0.28, 0.18, 0.10), Vec2::new(100.0, 14.0)),
            Transform::from_xyz(x, ground + 18.0, layers::RIVER + 0.02),
            terrain::visibility_bundle(),
            ChildOf(root),
        ));
    }
    for x in [2250.0, 2500.0, 2750.0] {
        spawn_platform(commands, asset_server, root, x, ground + 125.0);
    }

    spawn_water_sensor(
        commands,
        root,
        WaterKind::Swamp,
        Vec2::new(1550.0, ground + 24.0),
        Vec2::new(650.0, 70.0),
        360.0,
    );
    spawn_water_sensor(
        commands,
        root,
        WaterKind::Lake,
        Vec2::new(2500.0, ground + 40.0),
        Vec2::new(800.0, 100.0),
        500.0,
    );
    spawn_water_sensor(
        commands,
        root,
        WaterKind::River,
        Vec2::new(0.0, ground - terrain::UNDERGROUND_DROP + 24.0),
        Vec2::new(config.world_size().x, 40.0),
        900.0,
    );
}
