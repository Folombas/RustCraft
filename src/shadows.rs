use std::collections::HashMap;

use bevy::prelude::*;

use crate::config::WorldConfig;
use crate::layers;
use crate::menu::GameState;
use crate::sky::SunLight;
use crate::terrain;

pub struct ShadowsPlugin;

impl Plugin for ShadowsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, update_shadows)
            .add_systems(OnExit(GameState::Playing), cleanup_shadows);
    }
}

/// Маркирует объекты, от которых нужна тень.
#[derive(Component)]
pub struct ShadowTarget;

#[derive(Component)]
pub struct ShadowBlob {
    pub target: Entity,
    pub size: Vec2,
}

pub fn spawn_shadow(
    commands: &mut Commands,
    asset_server: &AssetServer,
    target: Entity,
    size: Vec2,
) {
    commands.spawn((
        ShadowBlob { target, size },
        Sprite {
            image: asset_server.load("shadows/blob.png"),
            custom_size: Some(Vec2::ONE),
            ..default()
        },
        Transform::from_xyz(0.0, 0.0, layers::SHADOW),
    ));
}

fn cleanup_shadows(mut commands: Commands, query: Query<Entity, With<ShadowBlob>>) {
    for entity in &query {
        commands.entity(entity).despawn();
    }
}

#[allow(clippy::type_complexity)] // Query намеренно разделяет цели и тени через маркеры.
fn update_shadows(
    light: Res<SunLight>,
    config: Res<WorldConfig>,
    target_query: Query<(Entity, &Transform), (With<ShadowTarget>, Without<ShadowBlob>)>,
    mut shadow_query: Query<(&ShadowBlob, &mut Transform, &mut Sprite), Without<ShadowTarget>>,
) {
    let targets: HashMap<Entity, Vec2> = target_query
        .iter()
        .map(|(entity, transform)| (entity, transform.translation.truncate()))
        .collect();

    for (blob, mut transform, mut sprite) in &mut shadow_query {
        let Some(target) = targets.get(&blob.target).copied() else {
            sprite.color.set_alpha(0.0);
            continue;
        };

        // Тень следует за реальным склоном, а не за плоской линией spawn.
        let ground_y = terrain::terrain_height(&config, target.x);
        let height = (target.y - ground_y).max(0.0);
        let spread = 1.0 + height / 250.0;
        let offset_x = -light.direction.x * height * 0.45;
        let alpha = (light.intensity * 0.28 / (1.0 + height / 180.0)).clamp(0.0, 0.28);

        transform.translation.x = target.x + offset_x;
        transform.translation.y = ground_y + 2.0;
        transform.scale = Vec3::new(blob.size.x * spread, blob.size.y * spread, 1.0);
        sprite.color.set_alpha(alpha);
    }
}
