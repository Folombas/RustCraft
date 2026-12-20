use bevy::prelude::*;
use avian2d::prelude::*;
use crate::menu::GameState;

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::Playing), spawn_player)
            .add_systems(
                Update,
                player_movement.run_if(in_state(GameState::Playing)),
            );
    }
}

#[derive(Component)]
pub struct Player {
    pub speed: f32,
    pub jump_force: f32,
}

fn spawn_player(mut commands: Commands) {
    commands.spawn((
        Sprite::from_color(Color::srgb(1.0, 0.2, 0.2), Vec2::new(32.0, 32.0)),
        Transform::from_xyz(0.0, 180.0, 1.0),
        Player { speed: 250.0, jump_force: 480.0 },
        RigidBody::Dynamic,
        Collider::rectangle(32.0, 32.0),
        LockedAxes::ROTATION_LOCKED,
    ));
}

fn player_movement(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut query: Query<(&Player, &mut LinearVelocity)>,
) {
    for (player, mut velocity) in query.iter_mut() {
        let mut direction = 0.0;
        if keyboard_input.pressed(KeyCode::KeyA) {
            direction -= 1.0;
        }
        if keyboard_input.pressed(KeyCode::KeyD) {
            direction += 1.0;
        }
        velocity.x = direction * player.speed;

        // Прыжок только когда игрок стоит на поверхности (вертикальная скорость ~0)
        let grounded = velocity.y.abs() < 1.0;
        if grounded && keyboard_input.just_pressed(KeyCode::Space) {
            velocity.y = player.jump_force;
        }
    }
}
