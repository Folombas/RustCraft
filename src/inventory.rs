use bevy::prelude::*;

/// Предметы игрока. Ресурс общий для сада, HUD и варки сидра.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Inventory {
    pub apples: u32,
    pub cider: u32,
}

impl Inventory {
    pub const APPLES_PER_CIDER: u32 = 3;

    pub fn collect_apple(&mut self) {
        self.apples = self.apples.saturating_add(1);
    }

    pub fn can_brew_cider(&self) -> bool {
        self.apples >= Self::APPLES_PER_CIDER
    }

    /// Списывает ингредиенты только при полном наборе рецепта.
    pub fn consume_cider_ingredients(&mut self) -> bool {
        if !self.can_brew_cider() {
            return false;
        }
        self.apples -= Self::APPLES_PER_CIDER;
        true
    }

    pub fn add_cider(&mut self) {
        self.cider = self.cider.saturating_add(1);
    }
}
