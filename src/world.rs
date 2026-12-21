use bevy::prelude::*;
use bevy_ecs_tilemap::prelude::*;
use avian2d::prelude::*;
use crate::menu::GameState;
use std::time::{SystemTime, UNIX_EPOCH};

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::Playing), spawn_world)
            .add_systems(
                Update,
                move_platforms.run_if(in_state(GameState::Playing)),
            );
    }
}

#[derive(Component)]
struct MovingPlatform {
    speed: f32,
    min_y: f32,
    max_y: f32,
}

struct SimpleRng(u64);

impl SimpleRng {
    fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next_u64(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0
    }

    fn range(&mut self, min: f32, max: f32) -> f32 {
        let t = ((self.next_u64() >> 33) as f32) / (u32::MAX as f32);
        min + t * (max - min)
    }
}

fn spawn_world(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    spawn_tilemap(&mut commands, &asset_server);
    spawn_walls(&mut commands);
    spawn_platforms(&mut commands, &mut meshes, &mut materials);
}

fn spawn_tilemap(commands: &mut Commands, asset_server: &AssetServer) {
    let texture_handle = asset_server.load("tiles.png");
    // Увеличиваем карту, чтобы заполнить экран
    let map_size = TilemapSize { x: 40, y: 25 };
    let tilemap_entity = commands.spawn_empty().id();
    let mut tile_storage = TileStorage::empty(map_size);
    let tile_size = 32.0_f32;

    for x in 0..map_size.x {
        for y in 0..map_size.y {
            let is_solid = y < 3;
            if !is_solid {
                continue;
            }

            let tile_pos = TilePos { x, y };
            let world_x = (x as f32 - (map_size.x as f32 - 1.0) / 2.0) * tile_size;
            let world_y = (y as f32 - (map_size.y as f32 - 1.0) / 2.0) * tile_size;

            let tile_entity = commands
                .spawn((
                    TileBundle {
                        position: tile_pos,
                        tilemap_id: TilemapId(tilemap_entity),
                        texture_index: TileTextureIndex(0),
                        ..Default::default()
                    },
                    Transform::from_xyz(world_x, world_y, 0.4),
                    RigidBody::Static,
                    Collider::rectangle(tile_size, tile_size),
                ))
                .id();

            tile_storage.set(&tile_pos, tile_entity);
        }
    }

    let tilemap_tile_size = TilemapTileSize { x: tile_size, y: tile_size };
    let grid_size = tilemap_tile_size.into();

    commands.entity(tilemap_entity).insert(TilemapBundle {
        grid_size,
        map_type: TilemapType::Square,
        size: map_size,
        storage: tile_storage,
        texture: TilemapTexture::Single(texture_handle),
        tile_size: tilemap_tile_size,
        anchor: TilemapAnchor::Center,
        ..Default::default()
    });
}

fn spawn_walls(commands: &mut Commands) {
    // Ширина карты: 40 * 32 = 1280, половина = 640
    let half_width = 640.0;
    let wall_thickness = 32.0;
    let wall_height = 2000.0;

    // Левая стена
    commands.spawn((
        RigidBody::Static,
        Collider::rectangle(wall_thickness, wall_height),
        Transform::from_xyz(-half_width - wall_thickness / 2.0, 0.0, 0.4),
    ));

    // Правая стена
    commands.spawn((
        RigidBody::Static,
        Collider::rectangle(wall_thickness, wall_height),
        Transform::from_xyz(half_width + wall_thickness / 2.0, 0.0, 0.4),
    ));
}

fn spawn_platforms(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ColorMaterial>,
) {
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(42);
    let mut rng = SimpleRng::new(seed);

    // Статические платформы (координаты в пределах новой карты)
    let static_platforms = [
        (-400.0, -80.0, 110.0),
        (300.0, -20.0, 120.0),
        (-100.0, 80.0, 100.0),
        (450.0, 150.0, 90.0),
        (-450.0, 180.0, 90.0),
        (0.0, 220.0, 100.0),
    ];
    let static_color = materials.add(Color::srgb(0.35, 0.65, 0.35));

    for (x, y, width) in static_platforms {
        let height = 20.0;
        commands.spawn((
            Mesh2d(meshes.add(Rectangle::new(width, height))),
            MeshMaterial2d(static_color.clone()),
            Transform::from_xyz(x, y, 0.4),
            RigidBody::Static,
            Collider::rectangle(width, height),
        ));
    }

    // Движущиеся платформы
    let moving_color = materials.add(Color::srgb(0.85, 0.55, 0.2));
    let count = 7;

    for i in 0..count {
        let width = rng.range(80.0, 140.0);
        let height = 20.0;
        let x = -500.0 + (1000.0 / (count as f32 - 1.0)) * (i as f32) + rng.range(-30.0, 30.0);
        let min_y = rng.range(-150.0, -40.0);
        let max_y = rng.range(150.0, 280.0);
        let start_y = rng.range(min_y + 10.0, max_y - 10.0);
        let speed = rng.range(45.0, 115.0);
        let direction = if i % 2 == 0 { 1.0 } else { -1.0 };

        commands.spawn((
            Mesh2d(meshes.add(Rectangle::new(width, height))),
            MeshMaterial2d(moving_color.clone()),
            Transform::from_xyz(x, start_y, 0.5),
            RigidBody::Kinematic,
            Collider::rectangle(width, height),
            LinearVelocity(Vec2::new(0.0, speed * direction)),
            MovingPlatform {
                speed,
                min_y,
                max_y,
            },
        ));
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
