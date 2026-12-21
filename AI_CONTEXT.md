# AI_CONTEXT.md — память проекта RustCraft

> Прочитай этот файл целиком перед изменением кода или предложением команд.

---

## 1. О проекте

**RustCraft** — учебно-практический 2D-платформер-песочница на Rust.
Идейный микс:
- **Mario** — платформинг, прыжки и уровни;
- **Terraria** — тайловый мир, добыча, строительство и процедурная генерация.

Развитие идёт итеративно, небольшими коммитами. Тесты являются основным способом проверки изменений вместо code review.

---

## 2. Пользователь и формат работы

- Имя: **sasha** (Alex Folombas).
- ОС: **Linux Mint 22.3**, терминал bash.
- Проект: `~/projects/Rust/RustCraft`.
- GitHub: `git@github.com:Folombas/RustCraft.git`, ветка **`main**`.
- Пользователь копирует готовые команды из ответа ИИ в терминал.
- Отвечать по-русски, давать один рабочий путь без множества альтернатив.
- Комментарии в коде писать по-русски, кратко.
- После изменений объяснять результат и предупреждать о возможных ошибках.

---

## 3. Технический стек

| Компонент | Версия | Примечание |
| :--- | :--- | :--- |
| Rust | **1.100.1** | edition 2024 |
| Cargo | **1.100.1** | |
| Bevy | **0.20.1** | ECS-движок |
| bevy_ecs_tilemap | **0.20.0** | тайловые карты |
| avian2d | **0.8.0** | 2D-физика и ShapeCaster |

`Cargo.toml` содержит оптимизации dev-профиля:

    [profile.dev]
    opt-level = 1

    [profile.dev.package."*"]
    opt-level = 3

Не предлагать более старые версии Bevy. Если API вызывает сомнение, сначала выполнить `cargo check` и использовать фактический вывод ошибки.

---

## 4. Структура проекта

    RustCraft/
    ├── AI_CONTEXT.md
    ├── README.md
    ├── Cargo.toml
    ├── Cargo.lock
    ├── .gitignore              # игнорируется /target
    ├── assets/
    │   └── tiles.png           # placeholder 32×32
    └── src/
        ├── main.rs             # App, DefaultPlugins, WindowPlugin, Camera2d
        ├── config.rs           # WorldConfig, world_size, half_width, tile_center
        ├── layers.rs           # константы z-слоёв сцены
        ├── menu.rs             # GameState, MenuPlugin, UI и menu_input
        ├── physics.rs          # PhysicsPlugins::default(), Gravity(-981)
        ├── player.rs           # PlayerPlugin, ShapeCaster, движение и визуал
        ├── world.rs            # WorldPlugin, WorldObject, уровень и cleanup
        ├── sky.rs              # SkyPlugin, день/ночь, звёзды и облака
        └── tests.rs            # отдельные unit-тесты проекта (только для cfg(test))

Основной архитектурный принцип: **отдельные Bevy-плагины и composition root в `main.rs`**.
`WorldConfig` — центральный ресурс конфигурации мира. `WorldObject` — общий component для всех solids.
`LevelRoot` — корень иерархии текущего уровня; все объекты уровня являются его потомками.

---

## 5. Что реализовано

- Borderless fullscreen на `MonitorSelection::Primary`, resizable window.
- `GameState::MainMenu` по умолчанию и переход в `Playing` по Enter/Space.
- Мир и игрок спавнятся в `OnEnter(Playing)`; при `OnExit(Playing)` удаляются их иерархии.
- Карта 40×25, тайл 32×32, земля `y < 3`, боковые невидимые стены.
- Шесть статических и семь движущихся платформ; moving platform — `RigidBody::Kinematic`.
- `WorldConfig::default()` содержит seed `42`; генерация не зависит от системного времени.
- Игрок: жёлтый Pac-Man-круг радиусом 16, `RigidBody::Dynamic`, `Collider::circle(16.0)`.
- Управление: стрелки влево/вправо, `ArrowUp`/`Space` для прыжка.
- Grounded проверяется downward `ShapeCaster` и `ShapeHits`, а не `abs(velocity.y)`.
- Есть coyote time `0.12s` и jump buffer `0.12s`.
- Солнце, луна, 50 звёзд, облака и 80-секундный цикл дня/ночи.
- Звёзды и облака хранят нормализованные координаты и пересчитываются при resize.
- Слои: `TILEMAP < STATIC_PLATFORM < MOVING_PLATFORM < PLAYER < NIGHT_OVERLAY < SKY`.
- `assets/tiles.png` — placeholder; остальная графика создаётся procedural mesh/sprite/UI.

---

## 6. Важные особенности Bevy 0.20 и Avian2D 0.8

1. `WindowResolution` принимает `(u32, u32)`, не `(f32, f32)`.
2. `Camera2d` спавнится как компонент: `commands.spawn(Camera2d)`.
3. `EventReader`/`EventWriter` заменены на `MessageReader`/`MessageWriter`.
4. В ядре Bevy bundles заменены кортежами компонентов; `TileBundle` и `TilemapBundle` из tilemap crate ещё используются.
5. `TextFont.font_size` использует `FontSize::Px(...)`.
6. `Collider::rectangle(w, h)` — правильный вызов Avian2D 0.8.
7. `TileBundle` не задаёт физический `Transform`; координаты тайла вычисляет `WorldConfig::tile_center`.
8. Для grounded нужен `use avian2d::math::RVec2;` — `RVec2` не экспортируется через `avian2d::prelude`.
9. `ShapeCaster` автоматически требует `ShapeHits` и обновляется в fixed schedule Avian.
10. При нескольких query с `&mut Transform` добавлять `Without<T>` для disjoint access. Иначе runtime падает с Bevy error `B0001`, даже если `cargo check` успешен.
11. `MonitorSelection::Current` может не выбрать monitor при creation window на X11; в проекте используется `MonitorSelection::Primary`.
12. При despawn родителя в Bevy 0.20 автоматически удаляются все потомки.
13. Первый full build Bevy может занять много времени; это не ошибка.

---

## 7. Git-процесс

- Ветка `main` связана с `origin/main`.
- Цикл: правка → тесты/проверки → `git add` → локальный commit → push после согласованной проверки.
- Префиксы: `chore:`, `feat:`, `feat(player):`, `feat(world):`, `fix:`, `test:`, `docs:`.
- `Cargo.lock` коммитится, как для бинарного проекта.
- Не терять существующие незакоммиченные изменения; при необходимости сначала сохранить их baseline commit.

---

## 8. Известные ограничения

- Камера статична; following camera ещё не реализована.
- Добыча/установка блоков, инвентарь, звуки и сохранение мира ещё не реализованы.
- `WorldObject` уже даёт общую точку для будущего редактирования, но серия platform entities ещё не сериализована.
- `assets/tiles.png` — один placeholder тайл.
- В runtime могут появляться предупреждения Vulkan об других ICD и `Outdated` swap chain; основное устройство NVIDIA работает, если приложение не падает.

---

## 9. План развития

1. Камера за игроком с `MainCamera` и плавным following.
2. Добыча/установка блоков через общий `WorldObject` и tilemap storage.
3. Сохранение/загрузка world config, seed и состояния объектов.
4. Процедурная генерация с `noise`.
5. Звуки, инвентарь и дополнительные состояния игры.

---

## 10. Правила работы с проектом

- Сначала читать актуальный код и `git status`.
- Не перезаписывать чужие незакоммиченные изменения.
- Делать маленькие коммиты и запускать `cargo check`/`cargo test` после каждого шага.
- Для runtime-изменений ECS проверять не только компиляцию, но и запуск приложения.
- Не предлагать устаревшие API Bevy и не переписывать проект без необходимости.
- Если пользователь просит только анализ или только команды, не вносить изменения.

---

## 11. Быстрая проверка

    cd ~/projects/Rust/RustCraft
    git status
    cargo check
    cargo test
    cargo run

---

_При крупных архитектурных изменениях обновлять этот файл._
