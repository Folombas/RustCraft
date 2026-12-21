use bevy::prelude::*;

use crate::audio::{AudioSettings, GameAudio, GameSound, play_game_sound};
use crate::config::WorldConfig;
use crate::harvest::ChoppableTree;
use crate::inventory::Inventory;
use crate::layers;
use crate::movement::Riding;
use crate::player::Player;
use crate::progression::ExperienceEvent;
use crate::terrain;

pub struct OrchardPlugin;

impl Plugin for OrchardPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            collect_ripe_apples.run_if(crate::menu::gameplay_active),
        );
    }
}

#[derive(Component)]
pub struct AppleTree {
    pub remaining: u32,
}

#[derive(Component)]
pub struct RipeApple {
    pub tree: Entity,
}

const COLLECTION_RADIUS: f32 = 60.0;
const APPLE_OFFSETS: [(f32, f32); 5] = [
    (-22.0, 18.0),
    (20.0, 28.0),
    (0.0, 40.0),
    (-30.0, 0.0),
    (28.0, 8.0),
];

pub(crate) fn in_collection_range(player: Vec2, apple: Vec2) -> bool {
    player.distance(apple) <= COLLECTION_RADIUS
}

/// Создаёт яблоневый сад на непрерывном рельефе. Яблоки являются детьми дерева,
/// поэтому всегда остаются привязанными к своей опоре.
pub fn spawn_orchard(
    commands: &mut Commands,
    asset_server: &AssetServer,
    config: &WorldConfig,
    level_root: Entity,
) {
    // Дерево рядом со spawn гарантирует доступный первый урожай.
    spawn_tree(
        commands,
        asset_server,
        level_root,
        Vec2::new(-120.0, terrain::terrain_height(config, -120.0) + 70.0),
        layers::TREE,
        5,
    );

    for x in [-1600.0, -2000.0, 2000.0, 3000.0] {
        spawn_tree(
            commands,
            asset_server,
            level_root,
            Vec2::new(x, terrain::terrain_height(config, x) + 70.0),
            layers::TREE,
            5,
        );
    }
}

fn spawn_tree(
    commands: &mut Commands,
    asset_server: &AssetServer,
    parent: Entity,
    local_position: Vec2,
    z: f32,
    apple_count: u32,
) -> Entity {
    let tree_size = Vec2::new(80.0, 140.0);
    let tree_entity = commands
        .spawn((
            AppleTree {
                remaining: apple_count,
            },
            ChoppableTree::new(),
            Sprite {
                image: asset_server.load("orchard/tree_oak.png"),
                custom_size: Some(tree_size),
                ..default()
            },
            Transform::from_xyz(local_position.x, local_position.y, z),
            Visibility::default(),
            InheritedVisibility::default(),
            ViewVisibility::default(),
            ChildOf(parent),
        ))
        .id();

    for (x, y) in APPLE_OFFSETS.into_iter().take(apple_count as usize) {
        commands.spawn((
            RipeApple { tree: tree_entity },
            Sprite {
                image: asset_server.load("orchard/apple.png"),
                custom_size: Some(Vec2::splat(20.0)),
                ..default()
            },
            Transform::from_xyz(x, y, layers::APPLE - layers::TREE),
            Visibility::default(),
            InheritedVisibility::default(),
            ViewVisibility::default(),
            ChildOf(tree_entity),
        ));
    }

    tree_entity
}

#[allow(clippy::too_many_arguments)]
fn collect_ripe_apples(
    mut commands: Commands,
    player_query: Query<(&GlobalTransform, Has<Riding>), With<Player>>,
    mut apple_query: Query<(Entity, &RipeApple, &GlobalTransform), Without<AppleTree>>,
    mut tree_query: Query<&mut AppleTree, Without<RipeApple>>,
    mut inventory: ResMut<Inventory>,
    mut xp_events: MessageWriter<ExperienceEvent>,
    audio: Res<GameAudio>,
    settings: Res<AudioSettings>,
) {
    let Ok((player_transform, riding)) = player_query.single() else {
        return;
    };
    if riding {
        return;
    }
    let player_position = player_transform.translation().truncate();

    for (apple_entity, apple, apple_transform) in &mut apple_query {
        let apple_position = apple_transform.translation().truncate();
        if !in_collection_range(player_position, apple_position) {
            continue;
        }

        commands.entity(apple_entity).despawn();
        inventory.collect_apple();
        if let Ok(mut tree) = tree_query.get_mut(apple.tree) {
            tree.remaining = tree.remaining.saturating_sub(1);
        }
        xp_events.write(ExperienceEvent { amount: 3 });
        play_game_sound(&mut commands, &audio, &settings, GameSound::Pickup);
    }
}
