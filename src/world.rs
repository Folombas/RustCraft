use avian2d::prelude::*;
use bevy::prelude::*;

use crate::biome;
use crate::biomes;
use crate::cider;
use crate::config::WorldConfig;
use crate::farm;
use crate::harvest;
use crate::menu::GameState;
use crate::orchard;
use crate::terrain;

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::Playing), spawn_world)
            .add_systems(OnExit(GameState::Playing), cleanup_world);
    }
}

/// Единый тип world-объекта для редактирования, сохранения и запросов.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorldObject {
    pub kind: WorldObjectKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorldObjectKind {
    Wall,
    Terrain,
    TerrainVisual,
    CaveFloor,
    CaveWall,
    CaveLedge,
}

impl WorldObject {
    pub const fn new(kind: WorldObjectKind) -> Self {
        Self { kind }
    }
}

/// Корень иерархии текущего уровня.
#[derive(Component)]
pub(crate) struct LevelRoot;

fn spawn_world(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    config: Res<WorldConfig>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let level_root = commands
        .spawn((
            LevelRoot,
            Transform::default(),
            Visibility::default(),
            InheritedVisibility::default(),
            ViewVisibility::default(),
        ))
        .id();

    terrain::spawn_underground(&mut commands, &config, level_root);
    terrain::spawn_terrain(
        &mut commands,
        &asset_server,
        &config,
        level_root,
        &mut meshes,
        &mut materials,
    );
    spawn_walls(&mut commands, &config, level_root);
    biomes::spawn_regions(&mut commands, &asset_server, &config, level_root);
    orchard::spawn_orchard(&mut commands, &asset_server, &config, level_root);
    cider::spawn_cider_station(&mut commands, &asset_server, &config, level_root);
    farm::spawn_farm(&mut commands, &asset_server, &config, level_root);
    harvest::spawn_resource_nodes(&mut commands, &asset_server, &config, level_root);
    biome::spawn_decorations(&mut commands, &asset_server, &config, level_root);
    biome::spawn_satellites(&mut commands, &asset_server, &config, level_root);
}

fn spawn_walls(commands: &mut Commands, config: &WorldConfig, level_root: Entity) {
    let half_width = config.half_width();
    let wall_thickness = config.wall_thickness;
    // Стены покрывают весь вертикальный мир, включая подземелье и небо.
    let wall_height = config.world_size().y + 400.0;

    for side in [-1.0, 1.0] {
        commands.spawn((
            RigidBody::Static,
            Collider::rectangle(wall_thickness, wall_height),
            Transform::from_xyz(side * (half_width + wall_thickness / 2.0), 0.0, layers_z()),
            WorldObject::new(WorldObjectKind::Wall),
            Visibility::default(),
            InheritedVisibility::default(),
            ViewVisibility::default(),
            ChildOf(level_root),
        ));
    }
}

fn layers_z() -> f32 {
    crate::layers::TILEMAP
}

pub(crate) fn cleanup_world(mut commands: Commands, query: Query<Entity, With<LevelRoot>>) {
    for entity in &query {
        commands.entity(entity).despawn();
    }
}
