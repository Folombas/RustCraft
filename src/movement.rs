use bevy::prelude::*;

/// Игрок верхом: физика игрока отключена, позиция синхронизируется с лошадью.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Riding {
    pub horse: Entity,
}

/// Модификаторы движения игрока. Каждый источник хранит свой множитель,
/// поэтому энергия, сезон и еда не перезаписывают друг друга.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Mover {
    pub energy_speed_multiplier: f32,
    pub energy_jump_multiplier: f32,
    pub season_speed_multiplier: f32,
    pub season_jump_multiplier: f32,
    pub buff_speed_multiplier: f32,
    pub buff_jump_multiplier: f32,
    pub progression_speed_multiplier: f32,
    pub biome_speed_multiplier: f32,
    pub biome_traction_multiplier: f32,
    pub traction: f32,
}

impl Default for Mover {
    fn default() -> Self {
        Self {
            energy_speed_multiplier: 1.0,
            energy_jump_multiplier: 1.0,
            season_speed_multiplier: 1.0,
            season_jump_multiplier: 1.0,
            buff_speed_multiplier: 1.0,
            buff_jump_multiplier: 1.0,
            progression_speed_multiplier: 1.0,
            biome_speed_multiplier: 1.0,
            biome_traction_multiplier: 1.0,
            traction: 20.0,
        }
    }
}

impl Mover {
    pub fn effective_speed(&self, base_speed: f32) -> f32 {
        base_speed
            * self.energy_speed_multiplier
            * self.season_speed_multiplier
            * self.buff_speed_multiplier
            * self.progression_speed_multiplier
            * self.biome_speed_multiplier
    }

    pub fn effective_traction(&self) -> f32 {
        (self.traction * self.biome_traction_multiplier).max(0.1)
    }

    pub fn effective_jump_force(&self, base_jump_force: f32) -> f32 {
        base_jump_force
            * self.energy_jump_multiplier
            * self.season_jump_multiplier
            * self.buff_jump_multiplier
    }
}
