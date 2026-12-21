# AI_CONTEXT.md — память проекта RustCraft

> Прочитай этот файл целиком перед изменением кода или предложением команд.

---

## 1. О проекте

**RustCraft** — учебно-практический 2D-платформер-песочница на Rust.
Идейный микс:
- **Mario** — платформинг, прыжки и уровни;
- **Terraria** — тайловый мир, добыча, строительство и процедурная генерация.

Развитие идёт итеративно. Тесты являются основным способом проверки изменений вместо code review.

---

## 2. Пользователь и формат работы

- Имя: **sasha** (Alex Folombas).
- ОС: **Linux Mint 22.3**, терминал bash.
- Проект: `~/projects/Rust/RustCraft`.
- GitHub: `git@github.com:Folombas/RustCraft.git`, ветка **`main`**.
- Отвечать по-русски, давать один рабочий путь без множества альтернатив.
- Комментарии в коде писать по-русски, кратко.
- После изменений объяснять результат и предупреждать о возможных ошибках.
- Push выполнять только по явному указанию пользователя. Локальные коммиты делаются по запросу;
  текущий handoff сохраняется отдельным documentation commit.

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
    │   ├── tiles.png           # atlas 96×32, сейчас не используется tilemap
    │   ├── tiles/              # отдельные 32×32 PNG для TilemapTexture::Vector
    │   ├── background/         # far/near горы с снегом и дымкой
    │   ├── sky/                # sun, moon и cloud PNG
    │   ├── shadows/blob.png    # оригинальная мягкая эллиптическая тень
    │   ├── LICENSES.md
    │   └── licenses/
    └── src/
        ├── main.rs             # App, DefaultPlugins, AssetPlugin и плагины
        ├── config.rs           # WorldConfig, world_size, ground_y, tile_center
        ├── camera.rs           # MainCamera, CameraRig, CameraPosition
        ├── layers.rs           # константы z-слоёв сцены
        ├── background.rs       # parallax и resize горизонта
        ├── menu.rs             # GameState, MenuPlugin, UI и menu_input
        ├── physics.rs          # PhysicsPlugins::default(), Gravity(-981)
        ├── player.rs           # PlayerPlugin, ShapeCaster, движение и визуал
        ├── world.rs            # WorldPlugin, WorldObject, уровень и cleanup
        ├── shadows.rs          # ShadowTarget, ShadowBlob и update_shadows
        ├── sky.rs              # SkyPlugin, день/ночь, небесные объекты
        └── tests.rs            # отдельные unit-тесты проекта (только для cfg(test))

Основной архитектурный принцип: **отдельные Bevy-плагины и composition root в `main.rs`**.
`WorldConfig` — центральный ресурс конфигурации мира. `WorldObject` — общий component для всех solids.
`LevelRoot` — корень иерархии текущего уровня; все объекты уровня являются его потомками.

---

## 5. Что реализовано

- Сейчас используется `Borderless fullscreen` на `MonitorSelection::Primary`, resizable window.
  Это известная проблема: стандартных системных кнопок закрытия нет; оконный режим отложен на вечер.
- `GameState::MainMenu` по умолчанию и переход в `Playing` по Enter/Space.
- Мир и игрок спавнятся в `OnEnter(Playing)`; при `OnExit(Playing)` удаляются их иерархии.
- Карта **120×60**, тайл 32×32, земля `y < 3`, боковые невидимые стены.
- Default `WorldConfig`: seed `42`; spawn вычисляется как `ground_y() + 100`.
- Шесть статических и семь движущихся платформ; moving platform — `RigidBody::Kinematic`.
- Y платформ задан относительно `ground_y()`, поэтому изменение высоты карты не ломает уровень.
- Визуал платформ — повторяющиеся child-sprites; collider остаётся одним на корневой entity.
- Игрок: жёлтый Pac-Man-круг радиусом 16, `RigidBody::Dynamic`, `Collider::circle(16.0)`.
- Управление: стрелки влево/вправо, `ArrowUp`/`Space` для прыжка.
- Grounded проверяется downward `ShapeCaster` и `ShapeHits`, а не `abs(velocity.y)`.
- Есть coyote time `0.12s` и jump buffer `0.12s`.
- Following camera: `CameraRig` с follow speed, look-ahead и vertical offset; clamp по world bounds.
- `CameraPosition` — ресурс текущей позиции камеры для экранно-привязанных небесных слоёв.
- Parallax-горы: far factor `0.05`, near factor `0.15`; формула `base + camera * (1 - factor)`.
- Горизонт гор пересчитывается при изменении высоты окна; края PNG сделаны бесшовными.
- Цикл дня и ночи длится **1440 секунд** и начинается с fraction `0.15` (утро).
- Солнце, луна, 50 звёзд и облака используют PNG; позиции компенсируют `CameraPosition`.
- Ночной оверлей также остаётся покрывать экран при движении камеры и resize.
- Мягкие blob-тени используют `assets/shadows/blob.png`; `SunLight` задаёт direction/intensity.
- Слои: горы < tilemap < тени < платформы/игрок < ночной оверлей < небо < UI.
- `TilemapTexture::Vector` использует три отдельных 32×32 PNG, потому что atlas feature не включена.
- `assets/tiles.png` — atlas 96×32 для будущего использования, сейчас tilemap его не загружает.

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
11. Родитель child-sprite должен иметь `Visibility`, `InheritedVisibility` и `ViewVisibility`; иначе появляются предупреждения `B0004`. У platform root они явно добавлены.
12. `MonitorSelection::Current` может не выбрать monitor при creation window на X11; в проекте используется `MonitorSelection::Primary`.
13. При despawn родителя в Bevy 0.20 автоматически удаляются все потомки.
14. `AssetPlugin.file_path` в проекте использует `concat!(env!("CARGO_MANIFEST_DIR"), "/assets")`; не заменять на относительный путь без проверки запуска.
15. Первый full build Bevy может занять много времени; это не ошибка.

---

## 7. Git-процесс

- Ветка `main` связана с `origin/main`; push выполняется пользователем вручную.
- Цикл: правка → тесты/проверки → `git add` → локальный commit → push после согласованной проверки.
- Префиксы: `chore:`, `feat:`, `feat(player):`, `feat(world):`, `fix:`, `test:`, `docs:`.
- `Cargo.lock` коммитится, как для бинарного проекта.
- Не терять существующие незакоммиченные изменения; при необходимости сначала сохранить их baseline commit.
- Шесть коммитов текущего этапа уже созданы локально:
  - `d1bf788` — tile textures;
  - `66c9879` — sky sprites;
  - `e1fabcf` — mountain and shadow artwork;
  - `73fab86` — camera, parallax, sky, shadows и тесты;
  - `80a9e45` — README;
  - `63e21e6` — AI_CONTEXT.
- Шесть предыдущих коммитов уже находятся в `origin/main` (`63e21e6`).
- Текущий handoff сохранён отдельным локальным `docs` commit и ещё не запушен.

---

## 8. Известные ограничения

- **Критично для пользователя:** текущий borderless fullscreen не даёт стандартных кнопок
  minimize/maximize/close справа вверху, и игровое окно трудно или невозможно закрыть.
  Это не исправлено в текущем handoff: работа отложена пользователем на вечер.
- Вечером нужно перейти на обычный оконный режим и добавить в игру кнопку меню.
  В меню должна быть кнопка **«Выйти из игры»**, завершающая приложение через проверенный
  Bevy 0.20 exit API. Не менять этот раздел без проверки фактического поведения окна.
- Тени стилизованные blob-тени, а не ray-traced/физически точные 3D-тени.
- Добыча/установка блоков, инвентарь, звуки и сохранение мира ещё не реализованы.
- `WorldObject` уже даёт общую точку для будущего редактирования, но серия platform entities ещё не сериализована.
- Atlas feature tilemap не включена; для atlas нужно отдельно включить feature и проверить UV.
- В runtime могут появляться предупреждения Vulkan об других ICD, `GLIBCXX_3.4.32` и `Outdated` swap chain;
  основное устройство NVIDIA работает, если приложение не падает.

---

## 9. План развития

1. **Вечером, по явному запросу пользователя:** обычный оконный режим вместо borderless
   fullscreen, чтобы справа вверху были стандартные minimize/maximize/close.
2. **Вечером:** кнопка открытия in-game menu и пункт **«Выйти из игры»**, завершающий приложение.
   После реализации проверить закрытие и выход в runtime, а не только компиляцию.
3. Добыча/установка блоков через общий `WorldObject` и tilemap storage.
4. Сохранение/загрузка world config, seed и состояния объектов.
5. Процедурная генерация с `noise`.
6. Звуки, инвентарь и дополнительные состояния игры.

---

## 10. Правила работы с проектом

- Сначала читать актуальный код и `git status`.
- Не перезаписывать чужие незакоммиченные изменения.
- Делать маленькие шаги и запускать `cargo check`/`cargo test` после каждого.
- Для runtime-изменений ECS проверять не только компиляцию, но и запуск приложения.
- Не предлагать устаревшие API Bevy и не переписывать проект без необходимости.
- Если пользователь просит только анализ или только команды, не вносить изменения.

---

## 11. Быстрая проверка

    cd ~/projects/Rust/RustCraft
    git status
    cargo fmt --check
    cargo check
    cargo test
    cargo clippy --all-targets -- -D warnings
    cargo run

---

## 12. Handoff текущей сессии — для продолжения другой нейросетью

### Срочный контекст

- Пользователь сообщил, что borderless fullscreen мешает закрыть игровое окно.
- Он явно отложил оконный режим и in-game menu с **«Выйти из игры»** на вечер.
- Не начинать эти изменения без нового запроса; сейчас нужен только сохранённый контекст.
- Предыдущие исправления grounded, RNG, cleanup и проверки слоёв сохранены и не подлежат откату.

### Что сделано в этой сессии

- Добавлены `CameraPlugin`, `MainCamera`, `CameraRig` и ресурс `CameraPosition`.
  Following camera имеет сглаживание, look-ahead, vertical offset и clamp по границам мира.
- Мир увеличен с 40×25 до **120×60** тайлов; spawn и платформы привязаны к `ground_y()`.
- Добавлены `BackgroundPlugin` и два parallax-слоя гор: far `0.05`, near `0.15`.
  Формула: `base + camera * (1 - factor)`. Горизонт пересчитывается при resize.
- Обновлён `SkyPlugin`: PNG солнца/луны/облаков, 50 звёзд, ночной оверлей,
  цикл **1440 секунд**, старт с fraction `0.15`. Небесные объекты компенсируют камеру.
- Добавлены `ShadowsPlugin`, `ShadowTarget`, `ShadowBlob` и мягкая тень `shadows/blob.png`.
  `SunLight` задаёт направление и интенсивность теней; это стилизованный 2D-эффект.
- Tilemap использует отдельные 32×32 PNG через `TilemapTexture::Vector`.
  Платформы рисуются повторяющимися child-sprites, а collider остаётся на корне.
- Для platform root явно добавлены `Visibility`, `InheritedVisibility`, `ViewVisibility`:
  это устранило runtime-warning `B0004`.
- Ассеты и лицензии собраны в `assets/`; исходные Kenney CC0 и оригинальные горы/тень
  описаны в `assets/LICENSES.md`.
- `AssetPlugin.file_path` использует абсолютный путь на основе `CARGO_MANIFEST_DIR`.

### Проверки и runtime

- Успешно: `cargo fmt --check`, `cargo check`, `cargo test` (**14 passed**),
  `cargo clippy --all-targets -- -D warnings`, `cargo build`.
- Runtime-скриншот проверен: земля, платформы, горы и небо отображаются;
  ошибок `B0001`, `B0004` и загрузки ассетов не наблюдалось.
- Предупреждения Vulkan об других ICD, `GLIBCXX_3.4.32` и `Outdated` остаются известными.
- Реальное изменение размера borderless fullscreen в X11 не удалось проверить:
  окно осталось 2560×1440. Логика resize горизонта покрыта unit-тестом.
- Собственный runtime-процесс остановлен; посторонние окна и процессы не трогать.

### Git и передача контекста

- Шесть предыдущих коммитов текущего этапа: `d1bf788`, `66c9879`, `e1fabcf`,
  `73fab86`, `80a9e45`, `63e21e6`; они уже находятся в `origin/main`.
- Текущий `docs` commit с этим handoff локальный и ещё не запушен.
- Push предыдущих коммитов выполнял пользователь; текущий handoff пока локальный.
- При продолжении сначала прочитать этот файл, `git status` и актуальный код.

---

_При крупных архитектурных изменениях обновлять этот файл._
