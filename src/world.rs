use bevy::prelude::*;
use bevy_ecs_tilemap::prelude::*;
use avian2d::prelude::*;
use crate::menu::GameState;

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::Playing), spawn_tilemap);
    }
}

fn spawn_tilemap(mut commands: Commands, asset_server: Res<AssetServer>) {
    let texture_handle = asset_server.load("tiles.png");
    let map_size = TilemapSize { x: 20, y: 15 };
    let tilemap_entity = commands.spawn_empty().id();
    let mut tile_storage = TileStorage::empty(map_size);

    let tile_size = 32.0_f32;

    for x in 0..map_size.x {
        for y in 0..map_size.y {
            // Уровень: земля внизу + две платформы
            let is_solid = y < 3
                || (y == 6 && (4..=7).contains(&x))
                || (y == 9 && (12..=16).contains(&x));

            if !is_solid {
                continue;
            }

            let tile_pos = TilePos { x, y };

            // Мировая координата центра тайла при TilemapAnchor::Center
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
                    Transform::from_xyz(world_x, world_y, 0.0),
                    RigidBody::Static,
                    Collider::rectangle(tile_size, tile_size),
                ))
                .id();

            tile_storage.set(&tile_pos, tile_entity);
        }
    }

    let tilemap_tile_size = TilemapTileSize { x: tile_size, y: tile_size };
    let grid_size = tilemap_tile_size.into();
    let map_type = TilemapType::Square;

    commands.entity(tilemap_entity).insert(TilemapBundle {
        grid_size,
        map_type,
        size: map_size,
        storage: tile_storage,
        texture: TilemapTexture::Single(texture_handle),
        tile_size: tilemap_tile_size,
        anchor: TilemapAnchor::Center,
        ..Default::default()
    });
}
