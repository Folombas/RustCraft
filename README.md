# RustCraft

2D-платформер-песочница на **Rust**, вдохновлённый *Mario* (платформинг) и *Terraria* (тайловый мир и строительство).

> Для ИИ-ассистентов: перед работой прочитайте `AI_CONTEXT.md` — там стек, архитектура, особенности Bevy 0.20 и правила проекта.

## Стек

- **Rust** 1.100.1, edition 2024
- **Bevy** 0.20.1 — ECS, рендеринг, UI и input
- **bevy_ecs_tilemap** 0.20.0 — тайловая карта
- **avian2d** 0.8.0 — 2D-физика и spatial queries

## Реализовано

- Borderless fullscreen на primary monitor, resizable window.
- Стартовое меню `MainMenu` и переход в `Playing` по `Enter`/`Space`.
- Детерминистический уровень **120×60 тайлов**, тайл 32×32, земля и боковые стены.
- Центральный ресурс `WorldConfig`: размеры мира, тайла, стен, spawn и seed генерации.
- Плавная following camera: look-ahead, vertical offset и clamp по границам мира.
- Игрок Pac-Man с динамическим телом, круглым collider и процедурным визуалом.
- Прыжок через `ShapeCaster`, coyote time и jump buffer; grounded проверяется нормалью контакта.
- Статические и движущиеся платформы. Физика находится на корневой entity, визуал собирается из повторяющихся тайлов.
- Parallax-горы с снежными вершинами и дымкой; горизонт пересчитывается при resize.
- Медленный цикл дня и ночи (1440 секунд), солнце, луна, звёзды и облака.
- Небесные объекты компенсируют движение камеры и остаются в экранных координатах.
- Мягкие blob-тени, направление и интенсивность которых зависят от `SunLight`.
- Общий компонент `WorldObject` и корневая иерархия уровня с очисткой при выходе из `Playing`.
- Ассеты Kenney CC0 и оригинальные производные гор/теней; лицензии собраны в `assets/LICENSES.md`.

## Управление

| Клавиша | Действие |
| :--- | :--- |
| `Enter` / `Space` в меню | Начать игру |
| `ArrowLeft` / `ArrowRight` | Движение влево / вправо |
| `ArrowUp` / `Space` | Прыжок с опоры |

## Запуск

```bash
cargo run
```

`AssetPlugin` использует абсолютный путь к `assets` на основе `CARGO_MANIFEST_DIR`, поэтому игра находит спрайты при запуске из корня проекта.

## Проверки

```bash
cargo fmt --check
cargo check
cargo test
cargo clippy --all-targets -- -D warnings
```

Отдельный набор тестов находится в `src/tests.rs`: детерминизм RNG, координаты мира, camera clamp, parallax и resize горизонта, ключевые кадры неба, видимость звёзд, порядок слоёв, grounded-нормали и cleanup иерархий.

## Структура исходников

```text
src/
  main.rs       # composition root и регистрация плагинов
  config.rs     # WorldConfig и расчёт координат мира
  camera.rs     # MainCamera, CameraRig, CameraPosition и following
  layers.rs     # константы z-слоёв сцены
  background.rs # parallax-горы и привязка горизонта к окну
  menu.rs       # GameState и стартовое меню
  physics.rs    # Avian2D и гравитация
  player.rs     # игрок, ShapeCaster, движение и визуал
  world.rs      # уровень, WorldObject, платформы и cleanup
  shadows.rs    # мягкие тени и SunLight
  sky.rs        # день/ночь, солнце, луна, звёзды и облака
  tests.rs      # отдельные unit-тесты проекта (только для cfg(test))
```

## План развития

- [ ] Добыча и установка блоков мышью
- [ ] Сохранение и загрузка мира
- [ ] Процедурная генерация с noise
- [ ] Звуки и инвентарь
- [ ] Дополнительные состояния игры

## Лицензия

MIT (или добавить позже). Графические ассеты имеют отдельные условия в `assets/LICENSES.md`.
