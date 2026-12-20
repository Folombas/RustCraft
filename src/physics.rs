use bevy::prelude::*;

pub struct PhysicsPlugin;

impl Plugin for PhysicsPlugin {
    fn build(&self, _app: &mut App) {
        // Здесь позже будут системы гравитации и коллизий (avian2d / bevy_rapier2d)
    }
}
