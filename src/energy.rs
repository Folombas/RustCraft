use bevy::prelude::*;

use crate::audio::{AudioSettings, GameAudio, GameSound, play_game_sound};
use crate::inventory::Inventory;
use crate::movement::Mover;

pub struct EnergyPlugin;

impl Plugin for EnergyPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EnergyConfig>()
            .add_message::<EnergyEvent>()
            .add_systems(
                Update,
                (
                    handle_food_input,
                    handle_energy_events,
                    apply_energy_penalties,
                )
                    .chain()
                    .run_if(crate::menu::gameplay_active),
            );
    }
}

/// Текущая и максимальная энергия игрока.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Energy {
    pub current: f32,
    pub max: f32,
}

impl Default for Energy {
    fn default() -> Self {
        Self::new(100.0, 100.0)
    }
}

impl Energy {
    pub fn new(current: f32, max: f32) -> Self {
        let max = max.max(1.0);
        Self {
            current: current.clamp(0.0, max),
            max,
        }
    }

    pub fn fraction(&self) -> f32 {
        (self.current / self.max.max(1.0)).clamp(0.0, 1.0)
    }

    pub fn fraction_with_buff(&self, buff: &Buff) -> f32 {
        if buff.max_energy_bonus == 0.0 {
            return self.fraction();
        }
        (self.current / (self.max + buff.max_energy_bonus).max(1.0)).clamp(0.0, 1.0)
    }

    pub fn is_depleted(&self) -> bool {
        self.current <= 0.0
    }

    /// Списывает энергию только при полном запасе. Действие не должно
    /// выполняться частично, если игрок не может его оплатить.
    pub fn spend(&mut self, amount: f32) -> bool {
        if amount < 0.0 || self.current + 0.0001 < amount {
            return false;
        }
        self.current = (self.current - amount).max(0.0);
        true
    }

    pub fn drain(&mut self, amount: f32) {
        self.current = (self.current - amount.max(0.0)).max(0.0);
    }

    pub fn restore(&mut self, amount: f32) {
        self.current = (self.current + amount.max(0.0)).min(self.max);
    }
}

/// Настройки балансируются в ресурсе, а не разбросаны по системам.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct EnergyConfig {
    pub run_drain_per_second: f32,
    pub jump_cost: f32,
    pub dash_cost: f32,
    pub double_jump_cost: f32,
    pub tool_cost: f32,
    pub fishing_cost: f32,
    pub rest_restore: f32,
    pub apple_restore: f32,
    pub carrot_restore: f32,
    pub cider_restore: f32,
}

impl Default for EnergyConfig {
    fn default() -> Self {
        Self {
            run_drain_per_second: 1.2,
            jump_cost: 4.0,
            dash_cost: 8.0,
            double_jump_cost: 6.0,
            tool_cost: 3.0,
            fishing_cost: 5.0,
            rest_restore: 20.0,
            apple_restore: 12.0,
            carrot_restore: 8.0,
            cider_restore: 25.0,
        }
    }
}

/// Временный бафф еды или напитка. При истечении срока все модификаторы сбрасываются.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Buff {
    pub speed_multiplier: f32,
    pub jump_multiplier: f32,
    pub max_energy_bonus: f32,
    pub remaining_seconds: f32,
}

impl Default for Buff {
    fn default() -> Self {
        Self::new(1.0, 1.0, 0.0, 0.0)
    }
}

impl Buff {
    pub fn new(
        speed_multiplier: f32,
        jump_multiplier: f32,
        max_energy_bonus: f32,
        remaining_seconds: f32,
    ) -> Self {
        Self {
            speed_multiplier,
            jump_multiplier,
            max_energy_bonus,
            remaining_seconds: remaining_seconds.max(0.0),
        }
    }

    pub fn tick(&mut self, delta_seconds: f32) {
        if self.remaining_seconds <= 0.0 {
            return;
        }
        self.remaining_seconds = (self.remaining_seconds - delta_seconds).max(0.0);
        if self.remaining_seconds == 0.0 {
            *self = Self::default();
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoodKind {
    Apple,
    Carrot,
    Cider,
}

/// Очередь действий, которые должны списать или восстановить энергию.
/// В Bevy 0.20 для такой очереди используется Message.
/// Варианты для дэша, сна и рыбалки подключаются по мере их игровых систем.
#[allow(dead_code)]
#[derive(Message, Debug, Clone, Copy, PartialEq)]
pub enum EnergyEvent {
    Jump,
    Dash,
    DoubleJump,
    ToolUse,
    Fish,
    Eat(FoodKind),
    Rest,
    Sleep,
}

fn consume_food(inventory: &mut Inventory, food: FoodKind) -> bool {
    let available = match food {
        FoodKind::Apple => &mut inventory.apples,
        FoodKind::Carrot => &mut inventory.carrots,
        FoodKind::Cider => &mut inventory.cider,
    };
    if *available == 0 {
        return false;
    }
    *available -= 1;
    true
}

fn sleep_loss(amount: u32) -> u32 {
    (amount / 4).max(u32::from(amount > 0))
}

/// Сон восстанавливает энергию, но забирает четверть запасов.
pub fn lose_resources_on_sleep(inventory: &mut Inventory) {
    inventory.apples -= sleep_loss(inventory.apples);
    inventory.carrots -= sleep_loss(inventory.carrots);
    inventory.cider -= sleep_loss(inventory.cider);
    inventory.grapes -= sleep_loss(inventory.grapes);
    inventory.wood -= sleep_loss(inventory.wood);
    inventory.stone -= sleep_loss(inventory.stone);
    inventory.sticks -= sleep_loss(inventory.sticks);
}

/// Pure-функция обработки события удобна для unit-тестов и будущих взаимодействий.
pub fn apply_energy_event(
    energy: &mut Energy,
    inventory: &mut Inventory,
    config: &EnergyConfig,
    event: EnergyEvent,
) -> bool {
    match event {
        EnergyEvent::Jump => energy.spend(config.jump_cost),
        EnergyEvent::Dash => energy.spend(config.dash_cost),
        EnergyEvent::DoubleJump => energy.spend(config.double_jump_cost),
        EnergyEvent::ToolUse => energy.spend(config.tool_cost),
        EnergyEvent::Fish => energy.spend(config.fishing_cost),
        EnergyEvent::Eat(food) => {
            if !consume_food(inventory, food) {
                return false;
            }
            let restored = match food {
                FoodKind::Apple => config.apple_restore,
                FoodKind::Carrot => config.carrot_restore,
                FoodKind::Cider => config.cider_restore,
            };
            energy.restore(restored);
            true
        }
        EnergyEvent::Rest => {
            energy.restore(config.rest_restore);
            true
        }
        EnergyEvent::Sleep => {
            lose_resources_on_sleep(inventory);
            energy.current = energy.max;
            true
        }
    }
}

/// Низкая энергия снижает скорость и прыжок; баффы применяются отдельными множителями.
pub fn energy_penalty(fraction: f32) -> (f32, f32) {
    if fraction <= 0.0 {
        (0.35, 0.55)
    } else if fraction < 0.25 {
        (0.65, 0.80)
    } else if fraction < 0.5 {
        (0.85, 0.95)
    } else {
        (1.0, 1.0)
    }
}

/// `R` съедает доступную еду в порядке яблоко → морковь → сидр.
fn handle_food_input(
    keyboard: Res<ButtonInput<KeyCode>>,
    inventory: Res<Inventory>,
    mut events: MessageWriter<EnergyEvent>,
) {
    if !keyboard.just_pressed(KeyCode::KeyR) {
        return;
    }
    let food = if inventory.apples > 0 {
        FoodKind::Apple
    } else if inventory.carrots > 0 {
        FoodKind::Carrot
    } else if inventory.cider > 0 {
        FoodKind::Cider
    } else {
        return;
    };
    events.write(EnergyEvent::Eat(food));
}

fn handle_energy_events(
    mut commands: Commands,
    mut events: MessageReader<EnergyEvent>,
    config: Res<EnergyConfig>,
    mut inventory: ResMut<Inventory>,
    mut energy_query: Query<&mut Energy>,
    audio: Res<GameAudio>,
    settings: Res<AudioSettings>,
) {
    let Ok(mut energy) = energy_query.single_mut() else {
        return;
    };
    for event in events.read() {
        let event = *event;
        let applied = apply_energy_event(&mut energy, &mut inventory, &config, event);
        if applied && matches!(event, EnergyEvent::Eat(_)) {
            play_game_sound(&mut commands, &audio, &settings, GameSound::Eat);
        }
    }
}

fn apply_energy_penalties(time: Res<Time>, mut query: Query<(&Energy, &mut Mover, &mut Buff)>) {
    for (energy, mut mover, mut buff) in &mut query {
        buff.tick(time.delta_secs());
        let (speed, jump) = energy_penalty(energy.fraction_with_buff(&buff));
        mover.energy_speed_multiplier = speed;
        mover.energy_jump_multiplier = jump;
        mover.buff_speed_multiplier = buff.speed_multiplier;
        mover.buff_jump_multiplier = buff.jump_multiplier;
    }
}
