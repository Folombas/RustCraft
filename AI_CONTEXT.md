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
    │   ├── orchard/            # дерево и спелые яблоки
    │   ├── human/              # человек: idle/run/jump и портреты
    │   ├── pet/                # спрайты приручённого зайки
    │   ├── robot/              # летающий дрон-компаньон
    │   ├── farm/               # морковь и почва грядок
    │   ├── cider/              # бочка, бутылка и иллюстрации книги
    │   ├── resources/          # пни, брёвна, камни и палки
    │   ├── tools/              # топор и кирка
    │   ├── sounds/             # CC0 OGG-эффекты рубки и добычи
    │   ├── fonts/              # Liberation Sans с кириллицей
    │   ├── LICENSES.md
    │   └── licenses/
    └── src/
        ├── main.rs             # App, DefaultPlugins, AssetPlugin и плагины
        ├── config.rs           # WorldConfig, world_size, ground_y, tile_center
        ├── camera.rs           # MainCamera, CameraRig, CameraPosition
        ├── layers.rs           # константы z-слоёв сцены
        ├── background.rs       # parallax и resize горизонта
        ├── animation.rs        # общий SpriteAnimation и animate_sprites
        ├── menu.rs             # GameState, стартовое меню, кнопки и справка
        ├── physics.rs          # PhysicsPlugins::default(), Gravity(-981)
        ├── player.rs           # человек, idle/run/jump, ShapeCaster и движение
        ├── pet.rs              # Pet, приручение, сытость, кормление и follow
        ├── robot.rs            # RobotCompanion, летающий дрон и follow
        ├── world.rs            # WorldPlugin, WorldObject, платформы и cleanup
        ├── inventory.rs        # ресурсы, инструменты, крафт и общий Inventory
        ├── audio.rs            # SoundEffects и одноразовые OGG-плееры
        ├── harvest.rs          # ChoppableTree, HarvestNode, удары и эффекты
        ├── tools.rs            # ToolState, hotbar и меню крафта
        ├── orchard.rs          # AppleTree, RipeApple и сбор урожая
        ├── farm.rs             # грядки, рост и повторный сбор моркови
        ├── game_ui.rs          # инвентарь, рюкзак, карта и метка героя
        ├── cider.rs            # CiderStation, BrewingState, HUD и книга рецептов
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
- `GameState::MainMenu` по умолчанию; кнопки мышью запуска, справки и выхода,
  переход в `Playing` по Enter/Space, справка открывается клавишей H.
- Мир и игрок спавнятся в `OnEnter(Playing)`; при `OnExit(Playing)` удаляются их иерархии.
- Карта **120×60**, тайл 32×32, земля `y < 3`, боковые невидимые стены.
- Default `WorldConfig`: seed `42`; spawn вычисляется как `ground_y() + 100`.
- Восемь статических и десять вертикально движущихся платформ; moving platform — `RigidBody::Kinematic`.
  Ширина, толщина, текстура и скорость варьируются; layout покрыт unit-тестом.
- Y платформ задан относительно `ground_y()`, поэтому изменение высоты карты не ломает уровень.
- Визуал платформ — повторяющиеся child-sprites; collider остаётся одним на корневой entity.
- `OrchardPlugin`: деревья на широких платформах и у spawn, пять спелых яблок на дерево.
  Яблоки — child-sprites платформы, собираются автоматически в радиусе 60 px.
- `Inventory` — общий ресурс `apples`, `carrots`, `cider`, `wood`, `stone`,
  `sticks`, `has_axe` и `has_pickaxe`; рецепт сидра использует ровно 3 яблока.
- `ToolPlugin`: `C` открывает крафт, `1/2/3` выбирают руки/топор/кирку.
  Рецепты: топор = 3 палки + 2 камня, кирка = 2 палки + 3 камня.
- `HarvestPlugin`: руки собирают палки и мелкие камни; топор рубит деревья
  за 3 удара (падение, пень, частицы, +4 древесины); кирка добывает большие
  камни за 3 удара (+4 камня). ЛКМ обрабатывает ближайшую доступную цель.
- Hotbar внизу содержит руки, топор, кирку, палки, древесину и камень.
  Ресурсные слоты показывают количество, а не несуществующие горячие клавиши.
- `FarmPlugin`: три грядки по четыре растения, рост 12 секунд, автоматический сбор
  спелой моркови в радиусе 70 px и последующее отрастание.
- `GameUiPlugin`: `I` — инвентарь, `Tab` — рюкзак, `M` — карта с живой меткой героя,
  `Esc` и мышь закрывают панели.
- `CiderPlugin`: бочка у spawn, варка 6 секунд, HUD и книга рецептов с иллюстрациями,
  схемой, кнопками «Сварить сидр» и «Закрыть». `B` открывает книгу, `E` у бочки открывает её у станции.
- Игрок: человек с CC0 atlas idle/run/jump, `RigidBody::Dynamic`,
  `Collider::rectangle(52, 92)`, cast shape 50×90; общий `AnimationPlugin`
  переключает кадры. Визуал героя масштабирован до 1.0, зайки — 2.5, дрона — 1.9.
- `PetPlugin`: дикий заяц становится приручённым после 3 кормлений морковью;
  `F` рядом с питомцем тратит одну морковь. Сытость падает, голодный питомец перестаёт следовать.
- `RobotPlugin`: летающий дрон следует за игроком с сглаживанием и синусоидальным покачиванием.
- Управление: стрелки влево/вправо, `ArrowUp`/`Space` для прыжка;
  `B` — книга рецептов, `E` у бочки — взаимодействие со станцией, `F` — кормление зайки,
  `C` — крафт, `1/2/3` — руки/топор/кирка, ЛКМ — добыча, мышь — кнопки UI.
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
- Слои: горы < tilemap < тени < платформы < станция/деревья/яблоки < грядки < питомец < робот < игрок < ночной оверлей < небо < UI.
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
16. Для кнопок Bevy 0.20 используйте `bevy::ui_widgets::{Button, ActivateOnPress}`,
   `bevy::ui::Pressed` и `bevy::picking::hover::Hovered`; старый `Interaction` deprecated.
   Кнопки книги проверены в runtime через `Changed<Pressed>`.
17. Для кириллического UI подключён `assets/fonts/LiberationSans-Regular.ttf` через
   `TextFont.font = asset_server.load(...).into()`; лицензия в `assets/licenses/`.
18. Одноразовые звуки воспроизводятся через `AudioPlayer::new(handle)` и
   `PlaybackSettings::DESPAWN` (handles хранятся в ресурсе `SoundEffects`).
19. При выборе цели добычи сначала фильтруются узлы, доступные текущему инструменту;
   ближайший неподходящий объект используется только для подсказки, если доступных нет.

---

## 7. Git-процесс

- Ветка `main` связана с `origin/main`; push выполняется пользователем вручную.
- Цикл: правка → тесты/проверки → `git add` → локальный commit → push после согласованной проверки.
- Префиксы: `chore:`, `feat:`, `feat(player):`, `feat(world):`, `fix:`, `test:`, `docs:`.
- `Cargo.lock` коммитится, как для бинарного проекта.
- Не терять существующие незакоммиченные изменения; при необходимости сначала сохранить их baseline commit.
- Предыдущий handoff `220ee63` уже находится в `origin/main`.
- Новые коммиты сада и сидра: `2fc462c` (orchard assets), `94baf65` (cider assets),
  `76ed407` (gameplay и тесты). Они локальные и ещё не запушены.
- Текущее обновление этого файла сохраняется отдельным локальным `docs` commit.

---

## 8. Известные ограничения

- **Критично для пользователя:** текущий borderless fullscreen не даёт стандартных кнопок
  minimize/maximize/close справа вверху, и игровое окно трудно или невозможно закрыть.
  Это не исправлено в текущем handoff: работа отложена пользователем на вечер.
- Вечером нужно перейти на обычный оконный режим и добавить в игру кнопку меню.
  В меню должна быть кнопка **«Выйти из игры»**, завершающая приложение через проверенный
  Bevy 0.20 exit API. Не менять этот раздел без проверки фактического поведения окна.
- Тени стилизованные blob-тени, а не ray-traced/физически точные 3D-тени.
- Добыча ресурсных узлов и CC0-звуки реализованы; установка блоков и сохранение мира ещё не реализованы.
- Яблоки не отрастают повторно после сбора всего дерева; это следующий шаг механики сада.
- В книге пока один рецепт; новые рецепты и сохранение открытых рецептов не реализованы.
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
3. Добыча/установка блоков через общий `WorldObject` и tilemap storage
   (сбор ресурсных узлов уже реализован).
4. Сохранение/загрузка world config, seed и состояния объектов.
5. Процедурная генерация с `noise`.
6. Дополнительные состояния игры, рецепты и повторный рост яблок.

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

## 12. Handoff предыдущей сессии — camera/assets

### Контекст

- Ранее пользователь сообщил, что borderless fullscreen мешает закрыть игровое окно,
  и отложил оконный режим с in-game menu **«Выйти из игры»**.
- В новой сессии запрошены платформы, сад и сидр; оконную задачу не реализовывать без отдельного запроса.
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

- Handoff `220ee63` и шесть предыдущих коммитов уже находятся в `origin/main`.
- Новые коммиты сада/сидра `2fc462c`, `94baf65`, `76ed407` локальные и ещё не запушены.
- Push выполнял пользователь; актуальный статус проверять через `git status`.
- При продолжении сначала прочитать этот файл, `git status` и актуальный код.

---

## 13. Handoff сада, платформ и сидра — текущая сессия

### Design-анализ популярных 2D-платформеров

- **Celeste**: coyote time и jump buffer уже есть в проекте; сохраняем forgiving game feel.
- **Terraria / Stardew Valley**: видимые узлы ресурсов и короткий цикл «собрать → станция → crafting».
- **Forager / Core Keeper**: понятная прогрессия через простые рецепты; не копируем сложный survival UI.
- Вертикальный срез намеренно небольшой: один рецепт, один инвентарь, одна бочка.

### Реализовано

- `static_platform_specs` и `moving_platform_specs`: 8 статических и 10 движущихся платформ,
  разные ширина/толщина/текстура/скорость; детерминизм seed проверен тестом.
- `OrchardPlugin`: `AppleTree`, `RipeApple`, деревья на широких платформах и у spawn,
  автоматический сбор в радиусе 60 px, общий `Inventory`.
- `CiderPlugin`: `CiderStation`, `BrewingState`, рецепт **3 яблока → 1 сидр за 6 секунд**.
  Ингредиенты списываются только при успешном старте и только у бочки.
- Книга рецептов на Bevy UI: русская Liberation Sans, иконки яблока/бочки/бутылки,
  схема, шаги, статус, кнопки варки и закрытия. `B` — переключение книги, `E` у бочки — открытие.
- HUD показывает количество яблок, сидра и оставшееся время варки.

### Проверки

- `cargo fmt --check`, `cargo check`, `cargo test` (**19 passed**),
  `cargo clippy --all-targets -- -D warnings`, `cargo build` — успешно.
- Runtime полностью проверен: сбор яблок (0→1→4), открытие книги, proximity к бочке,
  варка (4→1 яблоко), завершение через 6 секунд (сидр 0→1), закрытие книги.
- В runtime нет `B0001`, `B0004`, ошибок ассетов и panic; известны только Vulkan warnings.
- Собственный процесс остановлен.

### Git и следующие шаги

- Новые локальные коммиты: `2fc462c`, `94baf65`, `76ed407`;
  этот documentation handoff сохраняется отдельным локальным commit.
- На начало этой задачи `origin/main` был `220ee63`; push не выполнялся.
- Следующие шаги: повторный рост яблок, сохранение инвентаря/рецептов, новые рецепты.
- Оконный режим и выход из игры остаются отдельной отложенной задачей пользователя.

---

## 14. Handoff зайки, грядок и игровых панелей

### Реализовано в текущем срезе

- `player.rs`: Pac-Man заменён на зайку с CC0 sprite-листами `pet/rabbit_idle.png`
  (10 кадров 32×26) и `pet/rabbit_run.png` (6 кадров 32×26). `TextureAtlasLayout`
  и `RabbitAnimation` переключают кадры таймером; idle/run видимость зависит от
  горизонтальной скорости. Исходные кадры смотрят влево, поэтому flip инвертирован.
  Collider изменён на rectangle 42×44, cast shape — 40×42; coyote/jump buffer сохранены.
- `farm.rs`: три грядки по четыре растения, CC0 морковь Kenney и оригинальная почва.
  `CarrotPlant` хранит growth/ripe, растёт 12 секунд, собирается в радиусе 70 px
  и отрастает заново. Урожай попадает в `Inventory.carrots`.
- `inventory.rs`: добавлены морковь, `total_items` и `used_slots`; HUD показывает все три типа.
- `game_ui.rs`: панели `I` — инвентарь, `Tab` — рюкзак, `M` — карта, `Esc` — закрыть.
  Панели имеют кнопки закрытия; на карте `MapPlayerMarker` обновляется по GlobalTransform
  героя и world bounds. `menu.rs` получил кнопки «Начать игру», «Управление»,
  «Выйти из игры», портрет зайки и справку `H`.
- Добавлены original UI icon/map/soil assets и licensed rabbit/carrot assets;
  attribution находится в `assets/LICENSES.md`.
- В `src/tests.rs` теперь 25 тестов, включая рост/повторный сбор моркови,
  инвентарь, карту и зацикливание кадров анимации.

### Проверки и известные ошибки

- `cargo fmt`, `cargo check`, `cargo test` (25 passed) и
  `cargo clippy --all-targets -- -D warnings` successful после добавления среза.
- Первый runtime запустил panic `B0001` в `update_rabbit_pose`: два mutable Visibility
  query не были disjoint. Исправлены взаимные `Without<RabbitIdle>` / `Without<RabbitRun>`.
- Runtime после исправления успешно проверен: меню и справка `H`, вход в игру, анимированный
  заяц, сбор яблок и моркови (`5` яблок и `8` моркови в проверочном проходе), панели
  `I`/`Tab`/`M`, мышиная кнопка закрытия и живое обновление метки на карте.
- Кнопка «Выйти из игры» в стартовом меню проверена мышью: процесс завершился с кодом `0`.
  В логе после исправлений нет `B0001`, `B0004`, panic и ошибок загрузки ассетов;
  остаются известные Vulkan/GLIBCXX и Outdated swap chain warnings.
- Скриншоты проверки: `/tmp/rustcraft-menu-current.png`, `/tmp/rustcraft-help-current.png`,
  `/tmp/rustcraft-game-start.png`, `/tmp/rustcraft-inventory.png`,
  `/tmp/rustcraft-backpack.png`, `/tmp/rustcraft-map-moved.png`,
  `/tmp/rustcraft-carrot-inventory-long.png`.
- Оконный borderless fullscreen и in-game выход остаются отдельной отложенной задачей;
  кнопка выхода добавлена только в стартовое меню.

### Git

- `20cca03 chore(assets): add rabbit farm and interface artwork` — локальный commit ассетов.
- `a225072 feat(gameplay): add animated rabbit carrot farm and game panels` — игровой срез.
- Этот documentation handoff сохраняется отдельным локальным commit.
- Push не выполнялся; собственные runtime-процессы остановлены.

---

## 15. Handoff человека, питомца и летающего робота

### Реализовано

- `animation.rs`: общий `SpriteAnimation` и `AnimationPlugin` для покадровой анимации
  героя, питомца и робота. `next_animation_frame` зацикляет atlas-кадры.
- `player.rs`: основной герой теперь человек. Используются CC0 спрайты Kenney Toon
  Characters: `human/human_idle.png` (2 кадра 96×128), `human/human_run.png` (8 кадров)
  и `human/human_jump.png`. Idle/run/jump выбираются по `LinearVelocity`; collider —
  rectangle 42×72, cast shape — 40×70. Физика, coyote time и jump buffer сохранены.
- `pet.rs`: спрайты зайки перенесены в `assets/pet/`. Изначально он дикий и не следует за героем.
  Три кормления морковью дают `trust = 3` и приручают его. `F` рядом с питомцем
  списывает одну морковь через `Inventory::consume_carrot`; сытость растёт на 40,
  максимум 100, а после приручения медленно падает. При нулевой сытости следование останавливается.
- `robot.rs`: `RobotCompanion` — CC0 дрон NettySvit с двумя кадрами 48×48.
  Робот следует за героем без физики, с экспоненциальным сглаживанием и синусоидальным
  покачиванием; HUD показывает «Робот-помощник: на связи».
- `menu.rs` и `game_ui.rs` используют портрет и метку человека. В рюкзаке и на карте
  исправлены подписи: теперь это рюкзак и позиция героя, а не зайки.
- Лицензии Kenney Toon Characters и OpenGameArt Drone добавлены в `assets/LICENSES.md`.

### Проверки

- `cargo fmt --check`, `cargo check`, `cargo test` (**27 passed**) и
  `cargo clippy --all-targets -- -D warnings` — успешно.
- Runtime проверен после исправления фильтров видимости: мир, человек, заяц и дрон
  отображаются; ошибок `B0001`, `B0004`, panic и загрузки ассетов нет.
- Реальный сценарий: отсутствие моркови даёт сообщение; сбор урожая пополняет инвентарь;
  три нажатия `F` возле зайки меняют доверие `0/3 → 3/3`, статус становится «приручён»;
  после движения зайка следует за героем, а дрон сохраняет позицию рядом.
- Первоначальная ошибка pose-systems скрывала все entity с `Visibility`, потому что
  query не требовали маркеров спрайта. Исправлены `Or<(With<HumanIdle>, ...)>` и
  `Or<(With<PetIdle>, ...)>`; финальный runtime проверен после исправления.
- Известные Vulkan/GLIBCXX и Outdated swap chain warnings остаются вне игровой логики.
- Скриншоты: `/tmp/rustcraft-human-menu.png`, `/tmp/rustcraft-companions-game.png`,
  `/tmp/rustcraft-pet-fed.png`, `/tmp/rustcraft-pet-tamed.png`,
  `/tmp/rustcraft-pet-follows.png`, `/tmp/rustcraft-human-map.png`.

### Git

- `7d871db feat(companions): add human hero tamed pet and flying robot` — код и ассеты.
- README и этот handoff сохраняются отдельным documentation commit.
- Push не выполнялся; собственные runtime-процессы остановлены.
- Оконный borderless fullscreen и in-game выход остаются отдельной отложенной задачей.

---

---

## 16. Handoff увеличения персонажей, крафта и добычи ресурсов

### Реализовано в текущем срезе

- Персонажи увеличены: человек — масштаб 1.0, collider 52×92 и cast shape 50×90;
  заяка — масштаб 2.5, дрон — 1.9. Следование питомца и дрона скорректировано.
- `inventory.rs`: добавлены `wood`, `stone`, `sticks`, `has_axe`, `has_pickaxe`,
  `Tool`, методы сбора ресурсов и крафта. Инвентарь и рюкзак показывают все ресурсы.
- `tools.rs`: `ToolState`, `CraftingState`, hotbar из шести слотов и меню крафта.
  Топор = 3 палки + 2 камня, кирка = 2 палки + 3 камня. Клавиши `1/2/3`
  выбирают руки/топор/кирку, `C` открывает крафт.
- `harvest.rs`: `ChoppableTree`, `HarvestNode`, удары, выбор цели, падение дерева,
  пень, частицы, HUD и спавн узлов. Дерево даёт 4 древесины после 3 ударов топором;
  большой камень — 4 камня после 3 ударов киркой. Палки и мелкие камни собираются руками.
- `audio.rs`: одноразовые OGG-эффекты рубки, падения дерева, добычи и крафта
  через `AudioPlayer` + `PlaybackSettings::DESPAWN`.
- Добавлены CC0-ассеты и лицензии: инструменты, пни/брёвна/камни, поваленное дерево
  и звуки Kenney Impact Sounds. Оригинальная ветка `resources/stick.png` создана для проекта.
- Выбор цели исправлен: доступный текущему инструменту узел имеет приоритет над
  более близким неподходящим объектом. Неподходящая цель используется только для подсказки.

### Проверки

- `cargo fmt --check`, `cargo check`, `cargo test` (**34 passed**),
  `cargo clippy --all-targets -- -D warnings` — успешно.
- Runtime проверены: увеличенные персонажи, hotbar с палками, крафт топора со списанием
  ресурсов, выбор топора клавишей `2`, три удара по дереву, падение и +4 древесины.
- Логика кирки и строгих требований инструментов покрыта unit-тестами; полный runtime-сценарий
  добычи большого камня не завершён из-за неточной ручной навигации героя.
- В логе нет `B0001`, `B0004`, panic и ошибок загрузки ассетов; остаются известные
  Vulkan/GLIBCXX и Outdated swap chain warnings.
- Оконный режим и in-game выход остаются отдельной отложенной задачей пользователя.

### Git и следующие шаги

- Текущие изменения harvesting/hotbar/ассетов сохраняются локальными коммитами;
  push выполняется только по явному запросу пользователя.
- Следующие шаги: полный runtime-тест кирки, повторный рост яблок, сохранение мира,
  новые рецепты и оконный режим по отдельному запросу.

---

_При крупных архитектурных изменениях обновлять этот файл._
