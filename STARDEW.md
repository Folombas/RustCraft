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

Потоки данных:

```text
Ввод → EnergyEvent → energy.rs → Mover → player_movement
Time → SeasonClock / WeatherClock → Season / Weather → Mover, farm.rs, sky.rs
Грядка + вода + сезон → growth_multiplier → Crop → CropHarvested → Inventory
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

## 4. Тесты

В `src/tests.rs` теперь **47 тестов**: старые 38 сохранены, добавлены 9 новых.
Тесты проверяют траты и восстановление энергии, штрафы, баффы, еду, сон и потерю ресурсов,
смену сезонов и погоды, физику сезонов, стадии роста, воду, опору и инвентарь винограда.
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
- Интеграция с движением, инструментами, едой, фермой, инвентарём и небом.
- Unit-тесты и документация.

### Вертикальный срез

- Дэш и двойной прыжок с оплатой энергии; принудительный сон в кровати и восстановление у костра.
- Зимняя ледяная физика и замёрзшие мосты; осенние падающие листья-платформы.
- Летняя засуха и солнечные ожоги; весенние упругие грибы/лианы.
- Мотыга для новых грядок, лейка с расходом воды и энергии; размещение грядок на платформах,
  в горшках и на стенах.
- Рыбалка с натяжением лески и `ShapeCaster` для воды; рудные блоки, лестницы,
  факелы, кристаллы и редкие семена в `mining.rs`.

### Полировка и социальный слой

- `npc.rs`: вертикальные ярусы города, диалоги, отношения, подарки и доска заказов.
- Помощники-автоматизаторы: патрулирование, сбор урожая, домик и подзарядка.
- Артизанские станки и полный набор баффов: кофе/эль, сыр/рагу, острые блюда.
- Сохранение сезонов, погоды, культур и отношений, балансировка и UI энергии/погоды.
