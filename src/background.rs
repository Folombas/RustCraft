use bevy::prelude::*;

use crate::camera::MainCamera;
use crate::config::WorldConfig;
use crate::layers;

pub struct BackgroundPlugin;

impl Plugin for BackgroundPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_background)
            .add_systems(PostUpdate, update_parallax);
    }
}

#[derive(Component)]
pub struct ParallaxLayer {
    pub factor: f32,
    pub base_position: Vec2,
    pub sprite_size: Vec2,
}

/// Позиция parallax-слоя. factor = 0 почти неподвижен на экране,
/// factor = 1 движется как обычный объект мира.
pub(crate) fn parallax_position(base: Vec2, camera: Vec2, factor: f32) -> Vec2 {
    base + camera * (1.0 - factor)
}

/// Основание гор привязано к поверхности мира. По X слой сохраняет
/// parallax, а по Y не отрывается от земли при движении камеры.
pub(crate) fn mountain_base_position(x: f32, sprite_height: f32, surface_y: f32) -> Vec2 {
    Vec2::new(x, surface_y + sprite_height / 2.0 - 30.0)
}

fn spawn_background(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    config: Res<WorldConfig>,
) {
    let layer_data = [
        (
            "background/mountains-far.png",
            0.05,
            Vec2::new(2400.0, 375.0),
            layers::MOUNTAINS_FAR,
            0.55,
        ),
        (
            "background/mountains-near.png",
            0.15,
            Vec2::new(2400.0, 470.0),
            layers::MOUNTAINS_NEAR,
            0.72,
        ),
    ];

    for (path, factor, size, z, alpha) in layer_data {
        let base = mountain_base_position(0.0, size.y, config.ground_y());
        for copy in -1..=1 {
            let base_position = base + Vec2::new(copy as f32 * size.x, 0.0);
            commands.spawn((
                Sprite {
                    image: asset_server.load(path),
                    custom_size: Some(size),
                    color: Color::srgba(1.0, 1.0, 1.0, alpha),
                    ..default()
                },
                Transform::from_xyz(base_position.x, base_position.y, z),
                ParallaxLayer {
                    factor,
                    base_position,
                    sprite_size: size,
                },
            ));
        }
    }
}

fn update_parallax(
    config: Res<WorldConfig>,
    camera_query: Query<&Transform, With<MainCamera>>,
    mut layer_query: Query<(&ParallaxLayer, &mut Transform), Without<MainCamera>>,
) {
    let Ok(camera_transform) = camera_query.single() else {
        return;
    };
    let camera_position = camera_transform.translation.truncate();

    for (layer, mut transform) in &mut layer_query {
        let base = mountain_base_position(
            layer.base_position.x,
            layer.sprite_size.y,
            config.ground_y(),
        );
        let position = parallax_position(base, camera_position, layer.factor);
        transform.translation.x = position.x;
        // Горизонт привязан к миру по Y, иначе при подъёме появляется
        // светлая полоса между горами и рельефом.
        transform.translation.y = base.y;
    }
}
