use bevy::prelude::*;

/// Общий таймер покадровой анимации для героя и компаньонов.
#[derive(Component)]
pub struct SpriteAnimation {
    pub timer: Timer,
    pub frame_count: usize,
    pub playing: bool,
}

impl SpriteAnimation {
    pub fn new(frame_count: usize, frame_duration: f32) -> Self {
        Self {
            timer: Timer::from_seconds(frame_duration, TimerMode::Repeating),
            frame_count,
            playing: true,
        }
    }
}

pub struct AnimationPlugin;

impl Plugin for AnimationPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, animate_sprites);
    }
}

pub fn next_animation_frame(current: usize, frame_count: usize) -> usize {
    (current + 1) % frame_count
}

fn animate_sprites(time: Res<Time>, mut query: Query<(&mut SpriteAnimation, &mut Sprite)>) {
    for (mut animation, mut sprite) in &mut query {
        if !animation.playing {
            continue;
        }
        animation.timer.tick(time.delta());
        if animation.timer.just_finished()
            && let Some(atlas) = sprite.texture_atlas.as_mut()
        {
            atlas.index = next_animation_frame(atlas.index, animation.frame_count);
        }
    }
}
