//! How the things that the pet leaves behind fall and fade, on every system.

use std::f32::consts::TAU;

/// Seconds.
pub const FADE_IN: f32 = 0.15;
pub const FADE_OUT: f32 = 1.2;
pub const FEATHER_LIFE: f32 = 11.0;

/// From 0 to 1, for something of this age that is gone after `life` seconds.
pub fn opacity(age: f32, life: f32) -> f32 {
    (age / FADE_IN).min((life - age) / FADE_OUT).clamp(0.0, 1.0)
}

/// Seconds until something that only fades looks different. Few steps are enough to look smooth.
pub fn next_fade_in(age: f32, life: f32) -> f32 {
    if age < FADE_IN { 1.0 / 40.0 } else { (life - FADE_OUT - age).max(1.0 / 15.0) }
}

/// A feather that sways down to the ground and stays there until it has faded.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Feather {
    /// Top left corner, in screen pixels.
    pub x: f32,
    pub y: f32,
    /// Where `y` stops.
    lowest: f32,
    age: f32,
}

impl Feather {
    /// `middle` is where the pet lost it, and `size` is its width and height.
    pub fn new(middle: (f32, f32), size: (f32, f32), ground: f32) -> Self {
        Self { x: middle.0 - size.0 / 2.0, y: middle.1 - size.1 / 2.0, lowest: ground - size.1, age: 0.0 }
    }

    /// Call this when the ground is this much lower, or higher if it is negative.
    /// Returns whether the feather is still above it.
    pub fn ground_moved(&mut self, change: f32) -> bool {
        self.lowest += change;
        self.y <= self.lowest
    }

    /// Returns whether it is still there.
    pub fn update(&mut self, dt: f32, scale: f32) -> bool {
        self.age += dt;
        if self.y < self.lowest {
            self.y = (self.y + 48.0 * scale * dt).min(self.lowest);
            self.x += 46.0 * scale * (self.age * 0.55 * TAU).cos() * dt;
        }
        self.age < FEATHER_LIFE
    }

    pub fn opacity(&self) -> f32 {
        opacity(self.age, FEATHER_LIFE)
    }

    pub fn next_update_in(&self) -> f32 {
        if self.y < self.lowest { 1.0 / 40.0 } else { next_fade_in(self.age, FEATHER_LIFE) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_feather_sways_down_then_fades_away() {
        let mut feather = Feather::new((500.0, 100.0), (30.0, 20.0), 300.0);
        assert_eq!((feather.x, feather.y, feather.opacity()), (485.0, 90.0, 0.0));
        let (mut left, mut right, mut steps) = (feather.x, feather.x, 0);
        while feather.update(feather.next_update_in(), 1.0) {
            assert!(feather.y <= 280.0 && (0.0..=1.0).contains(&feather.opacity()));
            (left, right) = (left.min(feather.x), right.max(feather.x));
            steps += 1;
        }
        assert_eq!((feather.y, feather.opacity()), (280.0, 0.0));
        assert!((10.0..40.0).contains(&(right - left)), "sways {}", right - left);
        assert!(steps < 220, "{steps} steps");
    }

    #[test]
    fn a_feather_falls_on_when_the_ground_drops_and_is_gone_when_it_rises_past_it() {
        let mut feather = Feather::new((500.0, 100.0), (30.0, 20.0), 120.0);
        feather.update(1.0, 1.0);
        assert_eq!(feather.y, 100.0);
        assert!(feather.ground_moved(50.0));
        feather.update(1.0, 1.0);
        assert_eq!(feather.y, 148.0);
        assert!(!feather.ground_moved(-50.0));
    }
}
