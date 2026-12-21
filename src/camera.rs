use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::config::WorldConfig;
use crate::menu::GameState;
use crate::player::Player;

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CameraRig>()
            .init_resource::<CameraPosition>()
            .add_systems(Startup, spawn_camera)
            .add_systems(
                PostUpdate,
                follow_camera.run_if(in_state(GameState::Playing)),
            )
            .add_systems(PostUpdate, sync_camera_position.after(follow_camera));
    }
}

/// Маркирует основную 2D-камеру игры.
#[derive(Component)]
pub struct MainCamera;

/// Текущая позиция камеры в мировых координатах.
///
/// Небесные слои используют её, чтобы оставаться неподвижными на экране.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct CameraPosition(pub Vec2);

#[derive(Resource, Debug, Clone)]
pub struct CameraRig {
    pub follow_speed: f32,
    pub look_ahead: f32,
    pub vertical_offset: f32,
}

impl Default for CameraRig {
    fn default() -> Self {
        Self {
            follow_speed: 5.0,
            look_ahead: 80.0,
            vertical_offset: 0.0,
        }
    }
}

fn spawn_camera(
    mut commands: Commands,
    config: Res<WorldConfig>,
    window_query: Query<&Window, With<PrimaryWindow>>,
) {
    let height = window_query
        .single()
        .map(|window| window.height())
        .unwrap_or(1080.0);
    let initial_y = config.ground_y() + camera_frame_offset(height);
    commands.spawn((
        Camera2d,
        MainCamera,
        Transform::from_xyz(0.0, initial_y, 1000.0),
    ));
}

/// На старте линия травы находится на 60% высоты экрана: нижние 40%
/// показывают подземелье. Offset учитывает центр collider игрока.
pub(crate) fn camera_frame_offset(viewport_height: f32) -> f32 {
    (viewport_height * 0.1 - 46.0).max(0.0)
}

fn sync_camera_position(
    camera_query: Query<&Transform, With<MainCamera>>,
    mut position: ResMut<CameraPosition>,
) {
    if let Ok(transform) = camera_query.single() {
        position.0 = transform.translation.truncate();
    }
}

/// Ограничивает позицию камеры видимой областью мира.
/// Если окно больше мира, камера остаётся по центру.
pub(crate) fn clamp_camera_position(target: Vec2, viewport: Vec2, world_size: Vec2) -> Vec2 {
    let max_x = ((world_size.x - viewport.x) / 2.0).max(0.0);
    let max_y = ((world_size.y - viewport.y) / 2.0).max(0.0);
    Vec2::new(target.x.clamp(-max_x, max_x), target.y.clamp(-max_y, max_y))
}

pub(crate) fn follow_camera(
    time: Res<Time>,
    rig: Res<CameraRig>,
    config: Res<WorldConfig>,
    window_query: Query<&Window, With<PrimaryWindow>>,
    player_query: Query<(&Player, &Transform), Without<MainCamera>>,
    mut camera_query: Query<&mut Transform, (With<MainCamera>, Without<Player>)>,
) {
    let (Ok((player, player_transform)), Ok(mut camera_transform)) =
        (player_query.single(), camera_query.single_mut())
    else {
        return;
    };
    let (width, height) = window_query
        .single()
        .map(|window| (window.width(), window.height()))
        .unwrap_or((1920.0, 1080.0));

    let target = player_transform.translation.truncate()
        + Vec2::new(
            player.facing * rig.look_ahead,
            camera_frame_offset(height) + rig.vertical_offset,
        );
    let desired = clamp_camera_position(target, Vec2::new(width, height), config.world_size());
    let current = camera_transform.translation.truncate();
    let blend = (1.0 - (-rig.follow_speed * time.delta_secs()).exp()).clamp(0.0, 1.0);
    let next = current.lerp(desired, blend);

    camera_transform.translation.x = next.x;
    camera_transform.translation.y = next.y;
}
