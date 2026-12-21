# Stardew Valley mechanics — адаптация для side-view RustCraft

## 1. Текущий MVP

Реализованы базовые системы энергии, сезонов/погоды и вертикальной фермы.
Они встроены в существующие `player.rs`, `farm.rs`, `inventory.rs`, `harvest.rs` и `sky.rs`.
Оконный режим и кнопка выхода не изменяются.

### Новые модули и их взаимодействие

| Модуль | Роль | Взаимодействие |
| :--- | :--- | :--- |
| `movement.rs` | Component `Mover` с независимыми множителями энергии, сезона и баффов, а также трением | Читается `player.rs`, изменяется `energy.rs` и `season.rs` |
| `energy.rs` | `Energy`, `EnergyConfig`, `Buff`, `EnergyEvent`, траты, восстановление и штрафы | `player.rs`, `harvest.rs`, `inventory.rs`; события через `Message` |
| `season.rs` | `Season`, `SeasonClock`, `Weather`, `WeatherClock`, модификаторы физики | `movement.rs`, `vertical_farm.rs`, `sky.rs`; `SeasonChanged` и `WeatherChanged` |
| `vertical_farm.rs` | `CropKind`, `GrowthStage`, `PlotSupport`, `WaterLevel`, `Crop`, полив и рост | `farm.rs`, `inventory.rs`, `season.rs`; `CropHarvested` |
| `pause_menu.rs` | `AppState`, пауза, настройки звука, достижения и выход | `menu.rs`, `audio.rs`, `achievements.rs`, `progression.rs` |
| `audio.rs` | `AudioPlugin`, `GameAudio`, `AudioSettings`, CC0-эффекты | все игровые системы и UI |
| `inventory.rs` / `tools.rs` | `ItemKind`, `Hotbar`, тултипы, сортировка и крафт | ферма, лошадь, harvest, game_ui |
| `progression.rs` | `Experience`, `ExperienceEvent`, `LevelUp`, бонусы и HUD | игрок, ферма, лошадь, достижения |
| `achievements.rs` | `Achievements`, `AchievementId`, `AchievementUnlocked`, тосты | урожай, сезоны, уровни и лошадь |
| `horse.rs` | `Horse`, `HorseState`, `Riding`, уход и верховая езда | player, movement, season, inventory, audio |
| `biomes.rs` | `Biome`, `BiomeMap`, регионы, вода и tilemap | terrain, movement, farm, sky, fishing |
| `swamp_enemies.rs` | `Enemy`, `Frog`, `Mermaid`, AI и снаряды | player, energy, progression, audio |
| `vodyanoy_boss.rs` | `VodyanoyBoss`, `BossPhase`, арена и награда | swamp_enemies, inventory, achievements |
| `fishing.rs` | реестры рыб/приманок, skill и мини-игра | biomes, season, inventory, progression, audio |

Потоки данных:

```text
Ввод → EnergyEvent → energy.rs → Mover → player_movement
Time → SeasonClock / WeatherClock → Season / Weather → Mover, farm.rs, sky.rs
Грядка + вода + сезон → growth_multiplier → Crop → CropHarvested → Inventory
Ввод H → Horse::can_mount → Riding + ColliderDisabled → sync_rider
События урожая/уровней/поездок → Achievements → AchievementUnlocked → тост + звук
Позиция игрока → BiomeMap → Mover / farm / sky / фоновый звук
Q → Enemy::health → EnemyDefeated → BossDefeated → награда и achievement
Вода + G → FishingState → choose_fish → tick_reeling → FishCaught → Inventory + XP
```

В Bevy 0.20 для очередей сообщений используются `Message`, `MessageReader` и
`MessageWriter`; старый `EventReader` не используется.

## 2. Структуры данных

### Реализовано

```rust
#[derive(Component)]
pub struct Energy {
    pub current: f32,
    pub max: f32,
}

#[derive(Resource)]
pub enum Season {
    Spring,
    Summer,
    Autumn,
    Winter,
}

#[derive(Resource)]
pub enum Weather {
    Clear,
    Rain,
    Storm,
    Fog,
}

#[derive(Component)]
pub struct Buff {
    pub speed_multiplier: f32,
    pub jump_multiplier: f32,
    pub max_energy_bonus: f32,
    pub remaining_seconds: f32,
}

#[derive(Component)]
pub struct Crop {
    pub kind: CropKind,
    pub growth: f32,
    pub ripe: bool,
    pub stage: GrowthStage,
}

#[derive(Component)]
pub struct WaterLevel {
    pub current: f32,
    pub max: f32,
}
```

`CropKind` содержит `Carrot` и `Grape`; `GrowthStage` — `Seed`, `Sprout`,
`Growing`, `Ripe`. `PlotSupport` описывает `Ground`, `Platform`, `HangingPot`,
`Wall`, `Cave` и `Greenhouse`. Опоры platform/hanging pot/cave/greenhouse
подключаются при реализации размещения грядок.

`EnergyConfig` выносит стоимости бега, прыжка, дэша, двойного прыжка, инструментов
и рыбалки, а также восстановление от еды и отдыха в ресурс.

Новые структуры текущей реализации:

```rust
pub enum AppState { Playing, Paused }

pub struct AudioSettings { pub master_volume: f32 }

pub struct Experience {
    pub current: u32,
    pub level: u32,
    pub next_level: u32,
}

pub struct Riding { pub horse: Entity }

pub struct Horse {
    pub hunger: f32,
    pub thirst: f32,
    pub affection: f32,
    pub stamina: f32,
    pub max_stamina: f32,
    pub state: HorseState,
    pub tamed: bool,
    pub has_rider: bool,
}
```

`Achievements` — resource с `HashSet<AchievementId>`; `AchievementUnlocked`,
`HorseMounted`, `HorseDismounted`, `HorseFed` и `HorseDrank` являются `Message`.

Новые региональные и боевые структуры:

```rust
pub enum Biome { Meadow, Forest, Swamp, Lake, Cave, Alpine, Snow }
pub struct BiomeMap { pub regions: Vec<BiomeRegion>, pub current: Biome }
pub struct FishSpecies { /* rarity, weight, difficulty и условия среды */ }
pub struct Bait { /* consumable, bite_speed и favorite_species */ }
pub enum FishingMinigameState { Idle, Casting, WaitingForBite, Reeling, Caught, Escaped }
pub struct Enemy { pub kind: EnemyKind, pub health: u32, pub max_health: u32 /* ... */ }
pub struct Frog { pub state: FrogState /* ... */ }
pub struct Mermaid { pub state: MermaidState /* ... */ }
pub struct VodyanoyBoss { pub phase: BossPhase /* ... */ }
```

`FishRegistry`, `BaitRegistry`, `FishingConfig`, `FishingSkill`, `EnemyRegistry`
и `BossConfig` — ресурсы с балансом, а не константы внутри AI-систем.

### Планируемые структуры для следующих этапов

```rust
#[derive(Component)]
pub struct Npc {
    pub name: String,
    pub tier: u32,
}

#[derive(Component)]
pub struct Relationship {
    pub points: i32,
    pub level: u32,
}

#[derive(Component)]
pub struct Dialogue {
    pub lines: Vec<String>,
    pub index: usize,
}
```

`Npc`, `Relationship` и `Dialogue` пока являются проектом для `npc.rs`, а не
реализованной механикой. Для баффов позже добавятся сопротивление урону и
спецэффекты острых блюд; текущий `Buff` уже умеет менять скорость, прыжок,
максимальную эффективную энергию и срок действия.

## 3. Что уже работает

- `Energy` добавлен игроку; бег пассивно расходует энергию, прыжок и использование
  инструментов проверяют стоимость.
- Низкая энергия снижает скорость и высоту прыжка; при нуле движение блокируется.
- `R` съедает доступную еду: яблоко → морковь → сидр. Еда восстанавливает энергию.
- `EnergyEvent::Sleep` восстанавливает энергию и отнимает четверть ресурсов;
  интерфейс кровати/костра пока не реализован.
- `Buff` истекает по таймеру и сбрасывает свои модификаторы.
- Сезон меняется каждые 7 игровых дней (1440 секунд на день); погода меняется
  каждые 90 секунд. Зима уменьшает трение, весна увеличивает прыжок, осень добавляет
  ветра в полёте. Погода влияет на фон, видимость и влажность грядок.
- Существующие морковные грядки имеют `PlotSupport` и `WaterLevel`.
- На стене добавлена демонстрационная виноградная лиана; вертикальные культуры растут
  вверх. Урожай отправляет `CropHarvested` и попадает в инвентарь.
- Зимой открытые грядки не растут; `Cave` и `Greenhouse` поддерживают рост.
- `Esc` переключает `AppState::{Playing, Paused}`; пауза останавливает виртуальное
  время и показывает меню продолжения, настроек, достижений и выхода.
- `AudioSettings` управляет общей громкостью. Звуки прыжка, приземления, еды,
  урожая, сезона, UI, лошади, урона и достижений подключены через `GameAudio`.
- `Experience` и `LevelUp` дают бонусы уровня; `Achievements` хранит флаги и показывает
  уведомления. Опыт начисляется за урожай, добычу, исследование пещеры и лошадь.
- `Horse` имеет голод, жажду, привязанность, стamina и состояния Idle/Wandering/
  Following/Mounted/Eating/Tired. `E` ухаживает и кормит, `H` садит/спешивает.
  При посадке `Riding` отключает физику игрока; сезонные модификаторы действуют и на лошадь.
- Сено собирается с травяных узлов и используется для кормления лошади. Спрайты
  лошади пока fallback-цветные; новые CC0 ассеты можно подставить в `spawn_horse`.
- `BiomeMap` добавляет болото и озеро справа от фермы. Болото снижает скорость,
  трение и рост культур; лес увеличивает урожай; биом меняет свет и фоновый звук.
  Базовый региональный слой построен через `bevy_ecs_tilemap`.
- В болоте есть лягушки и русалки с pure AI-состояниями, sensor-зонами агрессии
  и водными снарядами. `Q` позволяет атаковать ближайшего врага.
- Водяной имеет три фазы, призыв лягушек, волны, гейзеры и ускорение в ярости.
  После победы снимается преграда, выдаётся легендарная приманка и достижение.
- Рыбалка имеет 12 видов рыб, 6 приманок, 3 удочки, условия среды, навык и
  mini-game с натяжением лески. `G` — заброс/удержание, `Z`/`X` — снасть/приманка.
  Рыба и приманки добавляются в инвентарь, а поимка даёт опыт.
- CC0-спрайты лягушки и рыбы скачаны с OpenGameArt; остальные элементы используют
  fallback. Исходные URL и лицензия — в `assets/LICENSES.md`.

## 4. Тесты

В `src/tests.rs` теперь **64 теста**: старые 54 сохранены, добавлены 10 новых.
Тесты проверяют траты и восстановление энергии, штрафы, баффы, еду, сон и потерю ресурсов,
смену сезонов и погоды, физику сезонов, стадии роста, воду, опору и инвентарь винограда,
а также паузу, громкость, достижения, уровни, лошадь, hotbar, сено, региональные
биомы, AI врагов, фазы босса, условия рыбалки, вываживание, навык и новые предметы.
Все новые механики имеют unit-тесты и проверены на граничных значениях.

Команды проверки:

```bash
cargo fmt --check
cargo check
cargo test
cargo clippy --all-targets -- -D warnings
```

Runtime также проверен: игра запускается в `Playing`, конфликтов query нет,
виноградная опора отображается, движение и еда по `R` работают.

## 5. Roadmap

### MVP — выполнен

- Базовые `energy.rs`, `season.rs`, `vertical_farm.rs` и `movement.rs`.
- `pause_menu.rs`, `audio.rs`, `progression.rs`, `achievements.rs` и `horse.rs`.
- `biomes.rs`, `swamp_enemies.rs`, `vodyanoy_boss.rs` и `fishing.rs` — базовый
  вертикальный регион с врагами, боссом и рыбалкой.
- Интеграция с движением, инструментами, едой, фермой, инвентарём, небом и UI.
- Unit-тесты и документация.

### Вертикальный срез

- Дэш и двойной прыжок с оплатой энергии; принудительный сон в кровати и восстановление у костра.
- Зимняя ледяная физика и замёрзшие мосты; осенние падающие листья-платформы.
- Летняя засуха и солнечные ожоги; весенние упругие грибы/лианы.
- Мотыга для новых грядок, лейка с расходом воды и энергии; размещение грядок на платформах,
  в горшках и на стенах.
- Продвинутая рыбалка: новые виды, снасти, анимации и баланс mini-game;
  рудные блоки, лестницы, факелы, кристаллы и редкие семена в `mining.rs`.

### Полировка и социальный слой

- `npc.rs`: вертикальные ярусы города, диалоги, отношения, подарки и доска заказов.
- Помощники-автоматизаторы: патрулирование, сбор урожая, домик и подзарядка.
- Артизанские станки и полный набор баффов: кофе/эль, сыр/рагу, острые блюда.
- Сохранение сезонов, погоды, культур и отношений, балансировка и UI энергии/погоды.
