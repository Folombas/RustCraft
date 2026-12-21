use bevy::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Hands,
    Axe,
    Pickaxe,
}

/// Предметы игрока. Ресурс общий для сада, крафта, hotbar и интерфейсов.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Inventory {
    pub apples: u32,
    pub carrots: u32,
    pub grapes: u32,
    pub cider: u32,
    pub wood: u32,
    pub stone: u32,
    pub sticks: u32,
    pub has_axe: bool,
    pub has_pickaxe: bool,
}

impl Inventory {
    pub const APPLES_PER_CIDER: u32 = 3;
    pub const AXE_STICKS: u32 = 3;
    pub const AXE_STONE: u32 = 2;
    pub const PICKAXE_STICKS: u32 = 2;
    pub const PICKAXE_STONE: u32 = 3;

    pub fn collect_apple(&mut self) {
        self.apples = self.apples.saturating_add(1);
    }

    pub fn collect_carrot(&mut self) {
        self.carrots = self.carrots.saturating_add(1);
    }

    pub fn collect_grapes(&mut self) {
        self.grapes = self.grapes.saturating_add(1);
    }

    pub fn collect_wood(&mut self, amount: u32) {
        self.wood = self.wood.saturating_add(amount);
    }

    pub fn collect_stone(&mut self, amount: u32) {
        self.stone = self.stone.saturating_add(amount);
    }

    pub fn collect_sticks(&mut self, amount: u32) {
        self.sticks = self.sticks.saturating_add(amount);
    }

    /// Списывает одну морковь при кормлении питомца.
    pub fn consume_carrot(&mut self) -> bool {
        if self.carrots == 0 {
            return false;
        }
        self.carrots -= 1;
        true
    }

    pub fn can_craft_axe(&self) -> bool {
        !self.has_axe && self.sticks >= Self::AXE_STICKS && self.stone >= Self::AXE_STONE
    }

    pub fn craft_axe(&mut self) -> bool {
        if !self.can_craft_axe() {
            return false;
        }
        self.sticks -= Self::AXE_STICKS;
        self.stone -= Self::AXE_STONE;
        self.has_axe = true;
        true
    }

    pub fn can_craft_pickaxe(&self) -> bool {
        !self.has_pickaxe
            && self.sticks >= Self::PICKAXE_STICKS
            && self.stone >= Self::PICKAXE_STONE
    }

    pub fn craft_pickaxe(&mut self) -> bool {
        if !self.can_craft_pickaxe() {
            return false;
        }
        self.sticks -= Self::PICKAXE_STICKS;
        self.stone -= Self::PICKAXE_STONE;
        self.has_pickaxe = true;
        true
    }

    /// Общее число предметов показывает, насколько заполнен рюкзак.
    pub fn total_items(&self) -> u32 {
        self.apples
            .saturating_add(self.carrots)
            .saturating_add(self.grapes)
            .saturating_add(self.cider)
            .saturating_add(self.wood)
            .saturating_add(self.stone)
            .saturating_add(self.sticks)
    }

    /// Число разных типов предметов и инструментов, занятых в рюкзаке.
    pub fn used_slots(&self) -> u32 {
        [
            self.apples > 0,
            self.carrots > 0,
            self.grapes > 0,
            self.cider > 0,
            self.wood > 0,
            self.stone > 0,
            self.sticks > 0,
            self.has_axe,
            self.has_pickaxe,
        ]
        .into_iter()
        .filter(|used| *used)
        .count() as u32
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
