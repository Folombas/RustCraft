use avian2d::prelude::*;
use bevy::prelude::*;
use bevy_ecs_tilemap::prelude::*;

use crate::cider;
use crate::config::WorldConfig;
use crate::farm;
use crate::harvest;
use crate::layers;
use crate::menu::GameState;
use crate::orchard;
use crate::shadows::{ShadowTarget, spawn_shadow};

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::Playing), spawn_world)
            .add_systems(OnExit(GameState::Playing), cleanup_world)
            .add_systems(Update, move_platforms.run_if(in_state(GameState::Playing)));
    }
}

/// Единый тип world-объекта для редактирования, сохранения и запросов.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorldObject {
    pub kind: WorldObjectKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorldObjectKind {
    Tile,
    Wall,
    StaticPlatform,
    MovingPlatform,
}

impl WorldObject {
    pub const fn new(kind: WorldObjectKind) -> Self {
        Self { kind }
    }
}

/// Корень иерархии текущего уровня.
#[derive(Component)]
pub(crate) struct LevelRoot;

#[derive(Component)]
struct MovingPlatform {
    speed: f32,
    min_y: f32,
    max_y: f32,
}

pub(crate) struct SimpleRng(u64);

impl SimpleRng {
    pub(crate) fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub(crate) fn next_u64(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0
    }

    pub(crate) fn range(&mut self, min: f32, max: f32) -> f32 {
        let t = ((self.next_u64() >> 32) as f32) / (u32::MAX as f32);
        min + t * (max - min)
    }
}

fn spawn_world(mut commands: Commands, asset_server: Res<AssetServer>, config: Res<WorldConfig>) {
    let level_root = commands
        .spawn((
            LevelRoot,
            Transform::default(),
            Visibility::default(),
            InheritedVisibility::default(),
            ViewVisibility::default(),
        ))
        .id();

    // Закрывает фон под землёй и не даёт горам просвечивать снизу.
    let ground_backdrop_height = config.world_size().y * 2.0;
    commands.spawn((
        Sprite::from_color(
            // Цвет совпадает с основным оттенком dirt, поэтому нижняя
            // граница тайлов не образует отдельную горизонтальную полосу.
            Color::srgb(201.0 / 255.0, 152.0 / 255.0, 105.0 / 255.0),
            Vec2::new(config.world_size().x + 400.0, ground_backdrop_height),
        ),
        Transform::from_xyz(
            0.0,
            config.ground_y() - ground_backdrop_height / 2.0,
            layers::TILEMAP - 0.01,
        ),
        ChildOf(level_root),
    ));

    spawn_tilemap(&mut commands, &asset_server, &config, level_root);
    spawn_walls(&mut commands, &config, level_root);
    let platform_anchors = spawn_platforms(&mut commands, &asset_server, &config, level_root);
    orchard::spawn_orchard(
        &mut commands,
        &asset_server,
        &config,
        &platform_anchors,
        level_root,
    );
    cider::spawn_cider_station(&mut commands, &asset_server, &config, level_root);
    farm::spawn_farm(&mut commands, &asset_server, &config, level_root);
    harvest::spawn_resource_nodes(&mut commands, &asset_server, &config, level_root);
}

fn spawn_tilemap(
    commands: &mut Commands,
    asset_server: &AssetServer,
    config: &WorldConfig,
    level_root: Entity,
) {
    let texture_handles = vec![
        asset_server.load("tiles/grass.png"),
        asset_server.load("tiles/dirt.png"),
        asset_server.load("tiles/platform.png"),
    ];
    let map_size = TilemapSize {
        x: config.map_width,
        y: config.map_height,
    };
    let tilemap_entity = commands.spawn(ChildOf(level_root)).id();
    let mut tile_storage = TileStorage::empty(map_size);
    let tile_size = config.tile_size;

    for x in 0..map_size.x {
        for y in 0..map_size.y {
            let is_solid = y < config.ground_rows;
            if !is_solid {
                continue;
            }

            let tile_pos = TilePos { x, y };
            let world_position = config.tile_center(x, y);
            let texture_index = if y == config.ground_rows - 1 { 0 } else { 1 };

            let tile_entity = commands
                .spawn((
                    TileBundle {
                        position: tile_pos,
                        tilemap_id: TilemapId(tilemap_entity),
                        texture_index: TileTextureIndex(texture_index),
                        ..Default::default()
                    },
                    Transform::from_xyz(world_position.x, world_position.y, layers::TILEMAP),
                    RigidBody::Static,
                    Collider::rectangle(tile_size, tile_size),
                    WorldObject::new(WorldObjectKind::Tile),
                    ChildOf(level_root),
                ))
                .id();

            tile_storage.set(&tile_pos, tile_entity);
        }
    }

    let tilemap_tile_size = TilemapTileSize {
        x: tile_size,
        y: tile_size,
    };
    let grid_size = tilemap_tile_size.into();

    commands.entity(tilemap_entity).insert(TilemapBundle {
        transform: Transform::from_xyz(0.0, 0.0, layers::TILEMAP),
        grid_size,
        map_type: TilemapType::Square,
        size: map_size,
        storage: tile_storage,
        texture: TilemapTexture::Vector(texture_handles),
        tile_size: tilemap_tile_size,
        anchor: TilemapAnchor::Center,
        ..Default::default()
    });
}

fn spawn_walls(commands: &mut Commands, config: &WorldConfig, level_root: Entity) {
    let half_width = config.half_width();
    let wall_thickness = config.wall_thickness;
    let wall_height = config.wall_height;

    commands.spawn((
        RigidBody::Static,
        Collider::rectangle(wall_thickness, wall_height),
        Transform::from_xyz(-half_width - wall_thickness / 2.0, 0.0, layers::TILEMAP),
        WorldObject::new(WorldObjectKind::Wall),
        ChildOf(level_root),
    ));

    commands.spawn((
        RigidBody::Static,
        Collider::rectangle(wall_thickness, wall_height),
        Transform::from_xyz(half_width + wall_thickness / 2.0, 0.0, layers::TILEMAP),
        WorldObject::new(WorldObjectKind::Wall),
        ChildOf(level_root),
    ));
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PlatformSpec {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub texture_index: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct MovingPlatformSpec {
    pub x: f32,
    pub min_y: f32,
    pub max_y: f32,
    pub start_y: f32,
    pub width: f32,
    pub height: f32,
    pub speed: f32,
    pub direction: f32,
    pub texture_index: usize,
}

pub(crate) struct PlatformAnchor {
    pub entity: Entity,
    pub width: f32,
    pub height: f32,
    pub z: f32,
}

pub(crate) fn static_platform_specs(config: &WorldConfig) -> Vec<PlatformSpec> {
    // Широкие платформы пригодны для садов; узкие и тонкие дают другую геометрию прыжка.
    let layouts = [
        (-0.82, 80.0, 96.0, 16.0, 0),
        (-0.62, 150.0, 180.0, 28.0, 1),
        (-0.38, 230.0, 72.0, 12.0, 2),
        (-0.12, 300.0, 220.0, 36.0, 0),
        (0.16, 370.0, 128.0, 20.0, 1),
        (0.42, 440.0, 80.0, 48.0, 2),
        (0.68, 510.0, 200.0, 24.0, 0),
        (0.86, 580.0, 112.0, 16.0, 1),
    ];
    layouts
        .into_iter()
        .map(
            |(x_frac, height, width, thickness, texture_index)| PlatformSpec {
                x: x_frac * config.half_width(),
                y: config.ground_y() + height,
                width,
                height: thickness,
                texture_index,
            },
        )
        .collect()
}

pub(crate) fn moving_platform_specs(config: &WorldConfig, seed: u64) -> Vec<MovingPlatformSpec> {
    let mut rng = SimpleRng::new(seed);
    let count = 10;
    let heights = [12.0, 20.0, 32.0, 44.0];
    let speeds = [28.0, 42.0, 58.0, 76.0, 96.0, 120.0, 145.0];
    (0..count)
        .map(|i| {
            let width = rng.range(64.0, 180.0);
            let height = heights[i % heights.len()];
            let x = -0.82 * config.half_width()
                + (1.64 * config.half_width() / (count as f32 - 1.0)) * (i as f32)
                + rng.range(-20.0, 20.0);
            let min_y = config.ground_y() + 60.0 + (i % 3) as f32 * 35.0;
            let max_y = config.ground_y() + 220.0 + (i % 4) as f32 * 45.0;
            let start_y = rng.range(min_y + 10.0, max_y - 10.0);
            let speed = speeds[i % speeds.len()];
            let direction = if i % 2 == 0 { 1.0 } else { -1.0 };
            MovingPlatformSpec {
                x,
                min_y,
                max_y,
                start_y,
                width,
                height,
                speed,
                direction,
                texture_index: i % 3,
            }
        })
        .collect()
}

fn spawn_platforms(
    commands: &mut Commands,
    asset_server: &AssetServer,
    config: &WorldConfig,
    level_root: Entity,
) -> Vec<PlatformAnchor> {
    let platform_textures = [
        asset_server.load("tiles/platform.png"),
        asset_server.load("tiles/grass.png"),
        asset_server.load("tiles/dirt.png"),
    ];
    let mut anchors = Vec::new();

    for spec in static_platform_specs(config) {
        let entity = commands
            .spawn((
                Transform::from_xyz(spec.x, spec.y, layers::STATIC_PLATFORM),
                Visibility::default(),
                InheritedVisibility::default(),
                ViewVisibility::default(),
                RigidBody::Static,
                Collider::rectangle(spec.width, spec.height),
                WorldObject::new(WorldObjectKind::StaticPlatform),
                ShadowTarget,
                ChildOf(level_root),
            ))
            .id();
        spawn_platform_visual(
            commands,
            entity,
            &platform_textures[spec.texture_index],
            spec.width,
            spec.height,
            config.tile_size,
        );
        spawn_shadow(
            commands,
            asset_server,
            entity,
            Vec2::new(spec.width * 0.8, 8.0),
            config.ground_y(),
        );
        anchors.push(PlatformAnchor {
            entity,
            width: spec.width,
            height: spec.height,
            z: layers::STATIC_PLATFORM,
        });
    }

    for spec in moving_platform_specs(config, config.seed) {
        let entity = commands
            .spawn((
                Transform::from_xyz(spec.x, spec.start_y, layers::MOVING_PLATFORM),
                Visibility::default(),
                InheritedVisibility::default(),
                ViewVisibility::default(),
                RigidBody::Kinematic,
                Collider::rectangle(spec.width, spec.height),
                LinearVelocity(Vec2::new(0.0, spec.speed * spec.direction)),
                MovingPlatform {
                    speed: spec.speed,
                    min_y: spec.min_y,
                    max_y: spec.max_y,
                },
                WorldObject::new(WorldObjectKind::MovingPlatform),
                ShadowTarget,
                ChildOf(level_root),
            ))
            .id();
        spawn_platform_visual(
            commands,
            entity,
            &platform_textures[spec.texture_index],
            spec.width,
            spec.height,
            config.tile_size,
        );
        spawn_shadow(
            commands,
            asset_server,
            entity,
            Vec2::new(spec.width * 0.8, 8.0),
            config.ground_y(),
        );
        anchors.push(PlatformAnchor {
            entity,
            width: spec.width,
            height: spec.height,
            z: layers::MOVING_PLATFORM,
        });
    }

    anchors
}

/// Рисует платформу повторяющимися тайловыми спрайтами.
/// Физика остаётся на корневой entity с одним collider.
fn spawn_platform_visual(
    commands: &mut Commands,
    parent: Entity,
    texture: &Handle<Image>,
    width: f32,
    height: f32,
    tile_size: f32,
) {
    let count = (width / tile_size).ceil().max(1.0) as usize;
    for i in 0..count {
        let offset = i as f32 * tile_size;
        let tile_width = (width - offset).min(tile_size);
        commands.spawn((
            Sprite {
                image: texture.clone(),
                custom_size: Some(Vec2::new(tile_width, height)),
                ..default()
            },
            Transform::from_xyz(-width / 2.0 + offset + tile_width / 2.0, 0.0, 0.0),
            ChildOf(parent),
        ));
    }
}

pub(crate) fn cleanup_world(mut commands: Commands, query: Query<Entity, With<LevelRoot>>) {
    for entity in &query {
        commands.entity(entity).despawn();
    }
}

fn move_platforms(mut query: Query<(&MovingPlatform, &Transform, &mut LinearVelocity)>) {
    for (platform, transform, mut velocity) in query.iter_mut() {
        let y = transform.translation.y;
        if y >= platform.max_y && velocity.y > 0.0 {
            velocity.y = -platform.speed;
        } else if y <= platform.min_y && velocity.y < 0.0 {
            velocity.y = platform.speed;
        }
    }
}
