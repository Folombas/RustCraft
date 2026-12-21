use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::camera::MainCamera;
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

pub(crate) fn mountain_base_position(x: f32, sprite_height: f32, window_height: f32) -> Vec2 {
    Vec2::new(x, -window_height / 2.0 - 30.0 + sprite_height / 2.0)
}

fn window_size(window_query: &Query<&Window, With<PrimaryWindow>>) -> (f32, f32) {
    window_query
        .single()
        .map(|window| (window.width(), window.height()))
        .unwrap_or((1920.0, 1080.0))
}

fn spawn_background(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    window_query: Query<&Window, With<PrimaryWindow>>,
) {
    let (_, height) = window_size(&window_query);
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
        // Нижний край слоя немного заходит за экран; земля перекрывает его снизу.
        // Так горы остаются на горизонте и при fullscreen/resize.
        let base = mountain_base_position(0.0, size.y, height);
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
    camera_query: Query<&Transform, With<MainCamera>>,
    window_query: Query<&Window, With<PrimaryWindow>>,
    mut layer_query: Query<(&ParallaxLayer, &mut Transform), Without<MainCamera>>,
) {
    let Ok(camera_transform) = camera_query.single() else {
        return;
    };
    let camera_position = camera_transform.translation.truncate();
    let (_, height) = window_size(&window_query);

    for (layer, mut transform) in &mut layer_query {
        // Y привязан к нижнему краю окна, поэтому resize не сдвигает горизонт.
        let base = mountain_base_position(layer.base_position.x, layer.sprite_size.y, height);
        let position = parallax_position(base, camera_position, layer.factor);
        transform.translation.x = position.x;
        transform.translation.y = position.y;
    }
}
