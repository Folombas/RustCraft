use avian2d::prelude::*;
use bevy::prelude::*;

pub struct PhysicsPlugin;

impl Plugin for PhysicsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(PhysicsPlugins::default());
        // Увеличиваем гравитацию для пиксельных единиц (1 метр ≈ 100 пикселей)
        app.insert_resource(Gravity(Vec2::new(0.0, -981.0)));
    }
}
