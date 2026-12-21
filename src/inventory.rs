use bevy::prelude::*;

pub const FISH_SPECIES_COUNT: usize = 12;
pub const BAIT_KIND_COUNT: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FishSpeciesId {
    MudPerch,
    SwampPike,
    GlassEel,
    LakeTrout,
    SilverCarp,
    MoonPerch,
    StormBass,
    FogRay,
    EmberKoi,
    CrystalCarp,
    AbyssSturgeon,
    LegendaryWaterDragon,
}

impl FishSpeciesId {
    pub const ALL: [Self; FISH_SPECIES_COUNT] = [
        Self::MudPerch,
        Self::SwampPike,
        Self::GlassEel,
        Self::LakeTrout,
        Self::SilverCarp,
        Self::MoonPerch,
        Self::StormBass,
        Self::FogRay,
        Self::EmberKoi,
        Self::CrystalCarp,
        Self::AbyssSturgeon,
        Self::LegendaryWaterDragon,
    ];

    pub const fn index(self) -> usize {
        self as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::MudPerch => "Болотный окунь",
            Self::SwampPike => "Болотная щука",
            Self::GlassEel => "Стеклянный угорь",
            Self::LakeTrout => "Озёрная форель",
            Self::SilverCarp => "Серебряный карп",
            Self::MoonPerch => "Лунный окунь",
            Self::StormBass => "Грозовой бас",
            Self::FogRay => "Туманный скат",
            Self::EmberKoi => "Угасающий карп",
            Self::CrystalCarp => "Хрустальный карп",
            Self::AbyssSturgeon => "Бездонный осётр",
            Self::LegendaryWaterDragon => "Легендарный водяной дракон",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BaitKind {
    Worm,
    Corn,
    Bread,
    Spinner,
    Wobbler,
    LegendaryLure,
}

impl BaitKind {
    pub const ALL: [Self; BAIT_KIND_COUNT] = [
        Self::Worm,
        Self::Corn,
        Self::Bread,
        Self::Spinner,
        Self::Wobbler,
        Self::LegendaryLure,
    ];

    pub const fn index(self) -> usize {
        self as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Worm => "Червь",
            Self::Corn => "Кукуруза",
            Self::Bread => "Хлеб",
            Self::Spinner => "Блесна",
            Self::Wobbler => "Воблер",
            Self::LegendaryLure => "Легендарная приманка",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tool {
    Hands,
    Axe,
    Pickaxe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemKind {
    Tool(Tool),
    Sticks,
    Wood,
    Stone,
    Apple,
    Carrot,
    Grapes,
    Cider,
    Hay,
    Fish(FishSpeciesId),
    Bait(BaitKind),
}

impl ItemKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Tool(Tool::Hands) => "Руки",
            Self::Tool(Tool::Axe) => "Топор",
            Self::Tool(Tool::Pickaxe) => "Кирка",
            Self::Sticks => "Палки",
            Self::Wood => "Древесина",
            Self::Stone => "Камень",
            Self::Apple => "Яблоко",
            Self::Carrot => "Морковь",
            Self::Grapes => "Виноград",
            Self::Cider => "Сидр",
            Self::Hay => "Сено",
            Self::Fish(id) => id.name(),
            Self::Bait(kind) => kind.name(),
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Tool(Tool::Hands) => "Базовое взаимодействие с миром",
            Self::Tool(Tool::Axe) => "Рубка деревьев",
            Self::Tool(Tool::Pickaxe) => "Добыча камней и руды",
            Self::Sticks => "Материал для крафта инструментов",
            Self::Wood => "Ресурс для крафта и строительства",
            Self::Stone => "Ресурс для инструментов",
            Self::Apple => "Еда и ингредиент сидра",
            Self::Carrot => "Еда, корм для питомца и лошади",
            Self::Grapes => "Урожай вертикальной фермы",
            Self::Cider => "Напиток с восстановлением энергии",
            Self::Hay => "Корм для лошади",
            Self::Fish(_) => "Рыба, добытая удочкой",
            Self::Bait(_) => "Приманка для рыбалки",
        }
    }

    pub fn count(self, inventory: &Inventory) -> u32 {
        match self {
            Self::Tool(Tool::Hands) => 1,
            Self::Tool(Tool::Axe) => u32::from(inventory.has_axe),
            Self::Tool(Tool::Pickaxe) => u32::from(inventory.has_pickaxe),
            Self::Sticks => inventory.sticks,
            Self::Wood => inventory.wood,
            Self::Stone => inventory.stone,
            Self::Apple => inventory.apples,
            Self::Carrot => inventory.carrots,
            Self::Grapes => inventory.grapes,
            Self::Cider => inventory.cider,
            Self::Hay => inventory.hay,
            Self::Fish(id) => inventory.fish[id.index()],
            Self::Bait(kind) => inventory.baits[kind.index()],
        }
    }

    pub fn tooltip(self, inventory: &Inventory) -> String {
        format!(
            "{}\nКоличество: {}\n{}",
            self.name(),
            self.count(inventory),
            self.description()
        )
    }

    fn type_rank(self) -> u8 {
        match self {
            Self::Tool(_) => 0,
            Self::Sticks | Self::Wood | Self::Stone => 1,
            Self::Apple | Self::Carrot | Self::Grapes | Self::Cider => 2,
            Self::Hay => 3,
            Self::Fish(_) => 4,
            Self::Bait(_) => 5,
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum SortMode {
    #[default]
    Type,
    Count,
    Alpha,
}

impl SortMode {
    pub fn next(self) -> Self {
        match self {
            Self::Type => Self::Count,
            Self::Count => Self::Alpha,
            Self::Alpha => Self::Type,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Type => "по типу",
            Self::Count => "по количеству",
            Self::Alpha => "по алфавиту",
        }
    }
}

#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hotbar {
    pub slots: [Option<ItemKind>; 9],
    pub active: usize,
}

impl Default for Hotbar {
    fn default() -> Self {
        Self {
            slots: [
                Some(ItemKind::Tool(Tool::Hands)),
                Some(ItemKind::Tool(Tool::Axe)),
                Some(ItemKind::Tool(Tool::Pickaxe)),
                Some(ItemKind::Apple),
                Some(ItemKind::Carrot),
                Some(ItemKind::Cider),
                Some(ItemKind::Hay),
                Some(ItemKind::Wood),
                Some(ItemKind::Stone),
            ],
            active: 0,
        }
    }
}

impl Hotbar {
    pub fn select(&mut self, index: usize) {
        if index < self.slots.len() {
            self.active = index;
        }
    }

    pub fn active_item(&self) -> Option<ItemKind> {
        self.slots.get(self.active).copied().flatten()
    }
}

/// Предметы игрока. Ресурс общий для сада, крафта, hotbar и интерфейсов.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Inventory {
    pub apples: u32,
    pub carrots: u32,
    pub grapes: u32,
    pub hay: u32,
    pub cider: u32,
    pub wood: u32,
    pub stone: u32,
    pub sticks: u32,
    pub fish: [u32; FISH_SPECIES_COUNT],
    pub baits: [u32; BAIT_KIND_COUNT],
    pub has_axe: bool,
    pub has_pickaxe: bool,
    pub sort_mode: SortMode,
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

    pub fn collect_hay(&mut self) {
        self.hay = self.hay.saturating_add(1);
    }

    pub fn consume_hay(&mut self) -> bool {
        if self.hay == 0 {
            return false;
        }
        self.hay -= 1;
        true
    }

    pub fn fish_count(&self, id: FishSpeciesId) -> u32 {
        self.fish[id.index()]
    }

    pub fn collect_fish(&mut self, id: FishSpeciesId, amount: u32) {
        let index = id.index();
        self.fish[index] = self.fish[index].saturating_add(amount);
    }

    pub fn bait_count(&self, kind: BaitKind) -> u32 {
        self.baits[kind.index()]
    }

    pub fn collect_bait(&mut self, kind: BaitKind, amount: u32) {
        let index = kind.index();
        self.baits[index] = self.baits[index].saturating_add(amount);
    }

    pub fn consume_bait(&mut self, kind: BaitKind) -> bool {
        let index = kind.index();
        if self.baits[index] == 0 {
            return false;
        }
        self.baits[index] -= 1;
        true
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

    pub fn items(&self) -> Vec<ItemKind> {
        let mut items = vec![ItemKind::Tool(Tool::Hands)];
        if self.has_axe {
            items.push(ItemKind::Tool(Tool::Axe));
        }
        if self.has_pickaxe {
            items.push(ItemKind::Tool(Tool::Pickaxe));
        }
        for (kind, count) in [
            (ItemKind::Sticks, self.sticks),
            (ItemKind::Wood, self.wood),
            (ItemKind::Stone, self.stone),
            (ItemKind::Apple, self.apples),
            (ItemKind::Carrot, self.carrots),
            (ItemKind::Grapes, self.grapes),
            (ItemKind::Cider, self.cider),
            (ItemKind::Hay, self.hay),
        ] {
            if count > 0 {
                items.push(kind);
            }
        }
        for id in FishSpeciesId::ALL {
            if self.fish_count(id) > 0 {
                items.push(ItemKind::Fish(id));
            }
        }
        for kind in BaitKind::ALL {
            if self.bait_count(kind) > 0 {
                items.push(ItemKind::Bait(kind));
            }
        }
        items
    }

    pub fn sort_next(&mut self) {
        self.sort_mode = self.sort_mode.next();
    }

    pub fn sorted_items(&self) -> Vec<ItemKind> {
        let mut items = self.items();
        match self.sort_mode {
            SortMode::Type => items.sort_by_key(|item| item.type_rank()),
            SortMode::Count => items.sort_by(|left, right| {
                right
                    .count(self)
                    .cmp(&left.count(self))
                    .then_with(|| left.name().cmp(right.name()))
            }),
            SortMode::Alpha => items.sort_by(|left, right| left.name().cmp(right.name())),
        }
        items
    }

    /// Общее число предметов показывает, насколько заполнен рюкзак.
    pub fn total_items(&self) -> u32 {
        self.apples
            .saturating_add(self.carrots)
            .saturating_add(self.grapes)
            .saturating_add(self.cider)
            .saturating_add(self.hay)
            .saturating_add(self.wood)
            .saturating_add(self.stone)
            .saturating_add(self.sticks)
            .saturating_add(
                self.fish
                    .iter()
                    .fold(0, |sum, count| sum.saturating_add(*count)),
            )
            .saturating_add(
                self.baits
                    .iter()
                    .fold(0, |sum, count| sum.saturating_add(*count)),
            )
    }

    /// Число разных типов предметов и инструментов, занятых в рюкзаке.
    pub fn used_slots(&self) -> u32 {
        let base = [
            self.apples > 0,
            self.carrots > 0,
            self.grapes > 0,
            self.cider > 0,
            self.hay > 0,
            self.wood > 0,
            self.stone > 0,
            self.sticks > 0,
            self.has_axe,
            self.has_pickaxe,
        ]
        .into_iter()
        .filter(|used| *used)
        .count() as u32;
        base + self.fish.iter().filter(|count| **count > 0).count() as u32
            + self.baits.iter().filter(|count| **count > 0).count() as u32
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
