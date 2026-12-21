use bevy::prelude::*;

use crate::audio::{AudioSettings, Sound, SoundEffects, play_sound};
use crate::cider::RecipeBookState;
use crate::config::WorldConfig;
use crate::energy::{Energy, EnergyConfig, EnergyEvent};
use crate::game_ui::GameUiState;
use crate::inventory::{Inventory, Tool};
use crate::layers;
use crate::menu::GameState;
use crate::movement::Riding;
use crate::player::Player;
use crate::progression::Experience;
use crate::terrain;
use crate::tools::{CraftingState, ToolState};

pub const TREE_HITS: u32 = 3;
pub const STONE_HITS: u32 = 3;
pub const TOOL_RANGE: f32 = 150.0;
const FALL_DURATION: f32 = 0.8;

pub struct HarvestPlugin;

impl Plugin for HarvestPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HarvestStatus>()
            .add_systems(OnEnter(GameState::Playing), spawn_harvest_hud)
            .add_systems(OnExit(GameState::Playing), cleanup_harvest)
            .add_systems(
                Update,
                (
                    use_tool,
                    animate_falling_trees,
                    update_particles,
                    update_harvest_hud,
                )
                    .run_if(crate::menu::gameplay_active),
            );
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeHit {
    Damaged,
    Felled,
    Ignored,
}

/// Дерево можно рубить только топором. После третьего удара начинается падение.
#[derive(Component, Debug, Clone)]
pub struct ChoppableTree {
    pub hp: u32,
    pub falling: bool,
}

impl ChoppableTree {
    pub fn new() -> Self {
        Self {
            hp: TREE_HITS,
            falling: false,
        }
    }

    pub fn hit(&mut self) -> TreeHit {
        if self.falling || self.hp == 0 {
            return TreeHit::Ignored;
        }
        self.hp -= 1;
        if self.hp == 0 {
            self.falling = true;
            TreeHit::Felled
        } else {
            TreeHit::Damaged
        }
    }
}

impl Default for ChoppableTree {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HarvestNodeKind {
    Stick,
    LooseStone,
    Stone,
    Hay,
}

#[derive(Component, Debug, Clone)]
pub struct HarvestNode {
    pub kind: HarvestNodeKind,
    pub hp: u32,
    pub required_tool: Tool,
    pub reward: u32,
}

impl HarvestNode {
    pub fn new(kind: HarvestNodeKind) -> Self {
        let (hp, required_tool, reward) = match kind {
            HarvestNodeKind::Stick => (1, Tool::Hands, 2),
            HarvestNodeKind::LooseStone => (1, Tool::Hands, 2),
            HarvestNodeKind::Stone => (STONE_HITS, Tool::Pickaxe, 4),
            HarvestNodeKind::Hay => (1, Tool::Hands, 1),
        };
        Self {
            kind,
            hp,
            required_tool,
            reward,
        }
    }

    pub fn can_use(&self, tool: Tool) -> bool {
        self.required_tool == tool
    }

    /// Возвращает true, если узел исчерпан и его нужно удалить.
    pub fn hit(&mut self) -> bool {
        if self.hp == 0 {
            return false;
        }
        self.hp -= 1;
        self.hp == 0
    }
}

#[derive(Component)]
struct FallingTree {
    base: Vec3,
    parent: Entity,
    progress: f32,
    direction: f32,
}

#[derive(Component)]
pub struct Stump;

#[derive(Component)]
struct Particle {
    velocity: Vec2,
    age: f32,
    lifetime: f32,
}

#[derive(Resource, Debug, Clone)]
pub struct HarvestStatus {
    pub message: String,
}

impl Default for HarvestStatus {
    fn default() -> Self {
        Self {
            message: "ЛКМ — действие инструментом | C — крафт | 1/2/3 — выбор".to_string(),
        }
    }
}

#[derive(Component)]
struct HarvestHudRoot;

#[derive(Component)]
struct HarvestHudText;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HarvestTargetKind {
    Tree,
    Node,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct HarvestTarget {
    pub(crate) kind: HarvestTargetKind,
    pub(crate) entity: Entity,
    pub(crate) distance: f32,
    pub(crate) usable: bool,
}

/// Выбирает ближайшую доступную цель. Если доступных целей нет, возвращает
/// ближайшую неподходящую, чтобы игра могла показать подсказку об инструменте.
pub(crate) fn select_harvest_target(targets: &[HarvestTarget]) -> Option<HarvestTarget> {
    let nearest_usable = targets
        .iter()
        .copied()
        .filter(|target| target.usable)
        .min_by(|left, right| left.distance.total_cmp(&right.distance));
    if nearest_usable.is_some() {
        return nearest_usable;
    }
    targets
        .iter()
        .copied()
        .min_by(|left, right| left.distance.total_cmp(&right.distance))
}

pub fn in_tool_range(player: Vec2, facing: f32, target: Vec2) -> bool {
    let offset = target - player;
    offset.length() <= TOOL_RANGE && offset.x * facing >= -20.0
}

/// Создаёт доступные для старта палки, мелкие камни и большие каменные узлы.
pub fn spawn_resource_nodes(
    commands: &mut Commands,
    asset_server: &AssetServer,
    config: &WorldConfig,
    level_root: Entity,
) {
    let specs = [
        (
            HarvestNodeKind::Stick,
            -220.0,
            "resources/stick.png",
            Vec2::new(32.0, 16.0),
        ),
        (
            HarvestNodeKind::Stick,
            80.0,
            "resources/stick.png",
            Vec2::new(32.0, 16.0),
        ),
        (
            HarvestNodeKind::Stick,
            300.0,
            "resources/stick.png",
            Vec2::new(32.0, 16.0),
        ),
        (
            HarvestNodeKind::LooseStone,
            -300.0,
            "resources/rock_small.png",
            Vec2::new(34.0, 20.0),
        ),
        (
            HarvestNodeKind::LooseStone,
            100.0,
            "resources/rock_small.png",
            Vec2::new(34.0, 20.0),
        ),
        (
            HarvestNodeKind::LooseStone,
            450.0,
            "resources/rock_small.png",
            Vec2::new(34.0, 20.0),
        ),
        (
            HarvestNodeKind::Stone,
            -650.0,
            "resources/rock_large.png",
            Vec2::new(60.0, 72.0),
        ),
        (
            HarvestNodeKind::Stone,
            650.0,
            "resources/rock_large.png",
            Vec2::new(60.0, 72.0),
        ),
        (
            HarvestNodeKind::Stone,
            1000.0,
            "resources/rock_large.png",
            Vec2::new(60.0, 72.0),
        ),
        (
            HarvestNodeKind::Hay,
            -100.0,
            "tiles/grass.png",
            Vec2::new(42.0, 24.0),
        ),
        (
            HarvestNodeKind::Hay,
            550.0,
            "tiles/grass.png",
            Vec2::new(42.0, 24.0),
        ),
    ];

    for (kind, x, path, size) in specs {
        let node = HarvestNode::new(kind);
        commands.spawn((
            node,
            Sprite {
                image: asset_server.load(path),
                custom_size: Some(size),
                ..default()
            },
            Transform::from_xyz(
                x,
                terrain::terrain_height(config, x) + size.y / 2.0,
                layers::RESOURCE,
            ),
            Visibility::default(),
            InheritedVisibility::default(),
            ViewVisibility::default(),
            ChildOf(level_root),
        ));
    }
}

fn text_font(asset_server: &AssetServer, size: f32) -> TextFont {
    TextFont {
        font: asset_server.load("fonts/LiberationSans-Regular.ttf").into(),
        font_size: FontSize::Px(size),
        ..default()
    }
}

fn spawn_harvest_hud(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(116.0),
                left: Val::Px(0.0),
                width: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                ..default()
            },
            HarvestHudRoot,
        ))
        .with_children(|root| {
            root.spawn((
                Text::new("ЛКМ — действие инструментом | C — крафт"),
                text_font(&asset_server, 20.0),
                TextColor(Color::WHITE),
                HarvestHudText,
            ));
        });
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn use_tool(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    sounds: Res<SoundEffects>,
    settings: Res<AudioSettings>,
    mouse: Res<ButtonInput<MouseButton>>,
    energy_config: Res<EnergyConfig>,
    mut energy_events: MessageWriter<EnergyEvent>,
    mut player_query: Query<
        (
            &Player,
            &GlobalTransform,
            &Energy,
            &mut Experience,
            Has<Riding>,
        ),
        With<Player>,
    >,
    tool_state: Res<ToolState>,
    mut inventory: ResMut<Inventory>,
    ui_state: Res<GameUiState>,
    crafting: Res<CraftingState>,
    book: Res<RecipeBookState>,
    mut status: ResMut<HarvestStatus>,
    mut tree_query: Query<
        (
            Entity,
            &mut ChoppableTree,
            &Transform,
            &GlobalTransform,
            &ChildOf,
        ),
        Without<Player>,
    >,
    mut node_query: Query<(Entity, &mut HarvestNode, &GlobalTransform), Without<Player>>,
) {
    if !mouse.just_pressed(MouseButton::Left)
        || ui_state.active_panel.is_some()
        || crafting.is_open
        || book.is_open
    {
        return;
    }
    let Ok((player, player_transform, energy, mut experience, riding)) = player_query.single_mut()
    else {
        return;
    };
    if riding {
        if mouse.just_pressed(MouseButton::Left) {
            status.message = "Спешитесь с лошади, чтобы использовать инструменты.".to_string();
        }
        return;
    }
    let player_position = player_transform.translation().truncate();
    let tool = tool_state.selected;

    // Сначала ищем доступную цель текущим инструментом. Неподходящая цель
    // используется только для подсказки, если доступных объектов рядом нет.
    let mut targets = Vec::new();
    for (entity, tree, _, global, _) in &mut tree_query {
        if tree.falling
            || !in_tool_range(
                player_position,
                player.facing,
                global.translation().truncate(),
            )
        {
            continue;
        }
        targets.push(HarvestTarget {
            kind: HarvestTargetKind::Tree,
            entity,
            distance: player_position.distance(global.translation().truncate()),
            usable: tool == Tool::Axe,
        });
    }
    for (entity, node, global) in &mut node_query {
        if !in_tool_range(
            player_position,
            player.facing,
            global.translation().truncate(),
        ) {
            continue;
        }
        targets.push(HarvestTarget {
            kind: HarvestTargetKind::Node,
            entity,
            distance: player_position.distance(global.translation().truncate()),
            usable: node.can_use(tool),
        });
    }

    let Some(target) = select_harvest_target(&targets) else {
        status.message = "Рядом нет дерева или камня для обработки.".to_string();
        return;
    };
    if target.usable {
        let has_energy = energy.current >= energy_config.tool_cost;
        if !has_energy {
            status.message = "Не хватает энергии для использования инструмента.".to_string();
            return;
        }
        energy_events.write(EnergyEvent::ToolUse);
    }
    match target.kind {
        HarvestTargetKind::Tree => hit_tree(
            &mut commands,
            &sounds,
            &settings,
            &asset_server,
            &mut tree_query,
            target.entity,
            tool,
            player.facing,
            &mut inventory,
            &mut experience,
            &mut status,
        ),
        HarvestTargetKind::Node => hit_node(
            &mut commands,
            &sounds,
            &settings,
            &mut node_query,
            target.entity,
            tool,
            &mut inventory,
            &mut experience,
            &mut status,
        ),
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn hit_tree(
    commands: &mut Commands,
    sounds: &SoundEffects,
    settings: &AudioSettings,
    asset_server: &AssetServer,
    query: &mut Query<
        (
            Entity,
            &mut ChoppableTree,
            &Transform,
            &GlobalTransform,
            &ChildOf,
        ),
        Without<Player>,
    >,
    entity: Entity,
    tool: Tool,
    facing: f32,
    inventory: &mut Inventory,
    experience: &mut Experience,
    status: &mut HarvestStatus,
) {
    let Ok((_, mut tree, local, global, child)) = query.get_mut(entity) else {
        return;
    };
    if tool != Tool::Axe {
        status.message = if inventory.has_axe {
            "Выберите топор клавишей 2.".to_string()
        } else {
            "Для рубки нужен топор. Сделайте его в меню C.".to_string()
        };
        return;
    }

    let position = global.translation();
    match tree.hit() {
        TreeHit::Damaged => {
            play_sound(commands, sounds, settings, Sound::Chop);
            spawn_particles(commands, position, Color::srgb(0.45, 0.25, 0.10), 6);
            status.message = format!("Удар по дереву! Осталось ударов: {}.", tree.hp);
        }
        TreeHit::Felled => {
            play_sound(commands, sounds, settings, Sound::TreeFall);
            inventory.collect_wood(4);
            experience.add_experience(8);
            spawn_particles(commands, position, Color::srgb(0.45, 0.25, 0.10), 12);
            start_tree_fall(
                commands,
                asset_server,
                entity,
                local,
                child.parent(),
                facing,
            );
            status.message = "Дерево падает! Получено 4 древесины.".to_string();
        }
        TreeHit::Ignored => {}
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn hit_node(
    commands: &mut Commands,
    sounds: &SoundEffects,
    settings: &AudioSettings,
    query: &mut Query<(Entity, &mut HarvestNode, &GlobalTransform), Without<Player>>,
    entity: Entity,
    tool: Tool,
    inventory: &mut Inventory,
    experience: &mut Experience,
    status: &mut HarvestStatus,
) {
    let Ok((_, mut node, global)) = query.get_mut(entity) else {
        return;
    };
    if !node.can_use(tool) {
        status.message = match node.required_tool {
            Tool::Hands => "Для сбора палок и мелких камней выберите руки клавишей 1.".to_string(),
            Tool::Axe => "Для рубки дерева выберите топор клавишей 2.".to_string(),
            Tool::Pickaxe => {
                if inventory.has_pickaxe {
                    "Выберите кирку клавишей 3.".to_string()
                } else {
                    "Для больших камней нужна кирка. Сделайте её в меню C.".to_string()
                }
            }
        };
        return;
    }

    let position = global.translation();
    let kind = node.kind;
    if node.hit() {
        commands.entity(entity).despawn();
        experience.add_experience(4);
        match kind {
            HarvestNodeKind::Stick => {
                inventory.collect_sticks(node.reward);
                play_sound(commands, sounds, settings, Sound::Chop);
                status.message = format!("Собрано палок: +{}.", node.reward);
            }
            HarvestNodeKind::LooseStone => {
                inventory.collect_stone(node.reward);
                play_sound(commands, sounds, settings, Sound::Mine);
                status.message = format!("Собрано камней: +{}.", node.reward);
            }
            HarvestNodeKind::Stone => {
                inventory.collect_stone(node.reward);
                play_sound(commands, sounds, settings, Sound::Mine);
                status.message = format!("Каменный узел добыт! Камень: +{}.", node.reward);
            }
            HarvestNodeKind::Hay => {
                inventory.collect_hay();
                play_sound(commands, sounds, settings, Sound::Chop);
                status.message = "Собрано сено для лошади.".to_string();
            }
        }
        spawn_particles(
            commands,
            position,
            match kind {
                HarvestNodeKind::Stick => Color::srgb(0.45, 0.25, 0.10),
                _ => Color::srgb(0.45, 0.48, 0.52),
            },
            8,
        );
    } else {
        play_sound(commands, sounds, settings, Sound::Mine);
        spawn_particles(commands, position, Color::srgb(0.45, 0.48, 0.52), 5);
        status.message = format!("Осталось ударов: {}.", node.hp);
    }
}

fn start_tree_fall(
    commands: &mut Commands,
    asset_server: &AssetServer,
    tree_entity: Entity,
    local: &Transform,
    parent: Entity,
    facing: f32,
) {
    let base = local.translation;
    commands.entity(tree_entity).despawn();
    commands.spawn((
        FallingTree {
            base,
            parent,
            progress: 0.0,
            direction: if facing >= 0.0 { 1.0 } else { -1.0 },
        },
        Sprite {
            image: asset_server.load("orchard/tree_oak_fall.png"),
            custom_size: Some(Vec2::new(140.0, 80.0)),
            ..default()
        },
        Transform::from_xyz(base.x, base.y - 30.0, base.z),
        Visibility::default(),
        InheritedVisibility::default(),
        ViewVisibility::default(),
        ChildOf(parent),
    ));
}

fn animate_falling_trees(
    time: Res<Time>,
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut query: Query<(Entity, &mut FallingTree, &mut Transform, &mut Sprite)>,
) {
    for (entity, mut falling, mut transform, mut sprite) in &mut query {
        falling.progress = (falling.progress + time.delta_secs() / FALL_DURATION).min(1.0);
        let progress = falling.progress;
        transform.translation.x = falling.base.x + falling.direction * progress * 120.0;
        transform.translation.y = falling.base.y - 30.0 - progress * 20.0;
        transform.rotation = Quat::from_rotation_z(falling.direction * progress * 0.35);
        sprite.color.set_alpha(1.0 - progress);

        if progress >= 1.0 {
            let base = falling.base;
            let parent = falling.parent;
            commands.entity(entity).despawn();
            spawn_stump(&mut commands, &asset_server, base, parent);
            spawn_particles(
                &mut commands,
                Vec3::new(base.x, base.y - 60.0, base.z),
                Color::srgb(0.55, 0.50, 0.42),
                10,
            );
        }
    }
}

fn spawn_stump(commands: &mut Commands, asset_server: &AssetServer, base: Vec3, parent: Entity) {
    commands.spawn((
        Stump,
        Sprite {
            image: asset_server.load("resources/stump.png"),
            custom_size: Some(Vec2::new(48.0, 30.0)),
            ..default()
        },
        Transform::from_xyz(base.x, base.y - 55.0, base.z - layers::TREE + layers::STUMP),
        Visibility::default(),
        InheritedVisibility::default(),
        ViewVisibility::default(),
        ChildOf(parent),
    ));
}

fn spawn_particles(commands: &mut Commands, position: Vec3, color: Color, count: usize) {
    for index in 0..count {
        let direction = if index % 2 == 0 { 1.0 } else { -1.0 };
        let speed = 45.0 + (index % 4) as f32 * 18.0;
        commands.spawn((
            Particle {
                velocity: Vec2::new(direction * speed, 90.0 + (index % 3) as f32 * 25.0),
                age: 0.0,
                lifetime: 0.65,
            },
            Sprite::from_color(color, Vec2::splat(6.0)),
            Transform::from_xyz(position.x, position.y, layers::PARTICLE),
            Visibility::default(),
            InheritedVisibility::default(),
            ViewVisibility::default(),
        ));
    }
}

fn update_particles(
    time: Res<Time>,
    mut commands: Commands,
    mut query: Query<(Entity, &mut Particle, &mut Transform, &mut Sprite)>,
) {
    for (entity, mut particle, mut transform, mut sprite) in &mut query {
        particle.age += time.delta_secs();
        if particle.age >= particle.lifetime {
            commands.entity(entity).despawn();
            continue;
        }
        particle.velocity.y -= 420.0 * time.delta_secs();
        transform.translation.x += particle.velocity.x * time.delta_secs();
        transform.translation.y += particle.velocity.y * time.delta_secs();
        sprite
            .color
            .set_alpha(1.0 - particle.age / particle.lifetime);
    }
}

fn update_harvest_hud(
    status: Res<HarvestStatus>,
    mut query: Query<&mut Text, With<HarvestHudText>>,
) {
    for mut text in &mut query {
        text.0 = status.message.clone();
    }
}

#[allow(clippy::type_complexity)]
fn cleanup_harvest(
    mut commands: Commands,
    roots: Query<Entity, Or<(With<Particle>, With<HarvestHudRoot>)>>,
) {
    for entity in &roots {
        commands.entity(entity).despawn();
    }
}
