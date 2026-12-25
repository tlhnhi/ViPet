//! In the air: flying, being held, thrown and falling.

use super::world::HEADROOM;
use super::{Activity, Pet, World};
use crate::character::Character;
use crate::scenery::Ledge;
use std::f32::consts::PI;
use std::mem;

// Distances are in pixels at 100% display scaling, and are multiplied by the scale of the bird.
const FLY_SPEED: f32 = 330.0;
/// The same for a loop on a wide screen, which is a long way.
const SOAR_SPEED: f32 = 450.0;
/// How much of the height above it the pet uses in a loop: at least, from where it is high, and at most.
const SOAR: (f32, f32, f32) = (0.35, 0.6, 0.95);
/// The chance of a high loop on an upright screen, and on a wide one, where it crosses the user's work.
const SOARS_HIGH: (f32, f32) = (0.85, 0.67);
/// How far a loop on a wide screen swings to each side, as a part of its height.
const WIDE_SWAY: f32 = 0.4;
/// Seconds. A small bird flies faster on a large screen, instead of being in the air for a quarter of a minute.
const LONGEST_LOOP: f32 = 6.0;
/// How far into the flight a bird on a phone loses its feather, so that there is something to see falling.
const FEATHER_COMES_LOOSE: f32 = 0.2;
const GRAVITY: f32 = 1800.0;
pub(super) const MAX_THROW_SPEED: f32 = 2200.0;
/// A window that shifts further than this startles the pet, in screen pixels.
const STARTLE_DISTANCE: f32 = 3.0;
/// Seconds of falling before the pet remembers that it has wings.
const FALL_BEFORE_FLYING: f32 = 0.35;
const THROW_WINDOW: f64 = 0.1;

/// What a flight is for.
#[derive(Clone, Copy)]
pub(super) enum Goal {
    /// To stand on this window, or on the ground.
    Land(Option<Ledge>),
    /// To take the pointer, or else to sit on it. It has moved away this many times so far.
    Pointer { steals: bool, chases: u32 },
    /// To leave the screen and get a note.
    Note,
}

pub(super) struct Flight {
    pub(super) from: (f32, f32),
    pub(super) to: (f32, f32),
    pub(super) goal: Goal,
    arc: f32,
    /// How far it swings to one side on the way up and to the other on the way down.
    sway: f32,
}

impl Flight {
    /// Straight there.
    pub(super) fn direct(from: (f32, f32), to: (f32, f32), goal: Goal) -> Self {
        Self { from, to, goal, arc: 0.0, sway: 0.0 }
    }

    /// Where the pet is after this part of the way, from 0 to 1.
    fn at(&self, part: f32) -> (f32, f32) {
        let (from, to) = (self.from, self.to);
        (
            from.0 + (to.0 - from.0) * part + self.sway * (2.0 * PI * part).sin(),
            from.1 + (to.1 - from.1) * part - self.arc * (part * PI).sin(),
        )
    }
}

impl Pet {
    /// Call this when the ground is suddenly higher or lower, as when a keyboard opens on a phone.
    /// The pet flies up or drops down to it, instead of being there at once.
    pub fn ground_moved(&mut self, world: &World) {
        let ground = world.area.ground;
        if self.perch.is_some() || self.activity == Activity::Held {
            return;
        }
        let new_flight = match &self.flight {
            Some(Flight { goal: Goal::Land(Some(_)) | Goal::Pointer { .. }, .. }) => return,
            Some(flight) => Some((flight.to.0, flight.goal)),
            None => (self.y > ground).then_some((self.x, Goal::Land(None))),
        };
        if let Some((x, goal)) = new_flight {
            self.take_off((x, ground), goal, world);
        } else if self.is_standing() && self.y < ground {
            self.fall((0.0, 0.0));
        }
    }

    /// Call this when the screen was turned. A flight now ends on the new ground, not where the old one was.
    /// A pet that stands or falls finds the new ground by itself.
    pub fn screen_turned(&mut self, world: &World) {
        if self.activity != Activity::Fly {
            return;
        }
        let Some(to) = self.flight.as_ref().map(|flight| flight.to) else {
            return;
        };
        let (low, high) = world.walkway(None);
        let ceiling = world.area.top + HEADROOM * world.scale();
        self.x = self.x.clamp(low, high);
        self.y = self.y.max(ceiling).min(world.area.ground);
        self.take_off((to.0.clamp(low, high), world.area.ground), Goal::Land(None), world);
    }

    /// Call this when the user chose another size. `world` has the bird of the new size.
    pub fn resized(&mut self, world: &World) {
        self.let_go_of_pointer();
        self.drop_note();
        if self.is_held() || self.is_outside() {
            return; // It follows the hand, or walks back in.
        }
        // A larger bird needs more room beside it, unless it is on its way out.
        let (low, high) = world.walkway(self.perch);
        let x = if self.is_fetching() { self.x } else { self.x.clamp(low, high) };
        let moved = mem::replace(&mut self.x, x) != x;
        if let Some(Flight { to, goal, .. }) = self.flight.as_ref().filter(|_| self.activity == Activity::Fly) {
            let (to, goal) = (*to, *goal);
            let fits = match goal {
                Goal::Note => self.out_of_sight(world),
                Goal::Land(perch) => {
                    let (low, high) = world.walkway(perch);
                    to.0.clamp(low, high)
                }
                Goal::Pointer { .. } => to.0,
            };
            if moved || fits != to.0 {
                self.take_off((fits, to.1), goal, world);
            }
        }
    }

    /// Flies to a random window or a spot on the ground, but not to the window `avoid`.
    pub(super) fn fly_somewhere(&mut self, world: &World, avoid: Option<isize>) {
        if !world.character.has("fly") {
            return self.fall((0.0, 0.0));
        }
        let mut ledges = world.usable_ledges();
        ledges.retain(|l| Some(l.window) != avoid);
        let perch = if !ledges.is_empty() && self.rng.unit() < 0.65 {
            let i = (self.rng.unit() * ledges.len() as f32) as usize;
            Some(ledges[i.min(ledges.len() - 1)])
        } else {
            None
        };
        // On a wide screen, not when it is annoyed or a window that moves startles it.
        let escapes = avoid.is_some() || self.activity == Activity::Annoyed;
        let soars = self.is_standing() && (world.is_upright() || !escapes);
        let (low, high) = world.walkway(perch);
        let mut x = self.rng.range(low, high);
        for _ in 0..4 {
            // Prefer a real journey over landing almost where it started.
            if (x - self.x).abs() > 150.0 * world.scale() {
                break;
            }
            x = self.rng.range(low, high);
        }
        self.take_off((x, perch.map_or(world.area.ground, |l| l.y)), Goal::Land(perch), world);
        if soars {
            self.soar(world);
        }
    }

    /// Makes the flight that just began a wide loop, usually high up the screen.
    pub(super) fn soar(&mut self, world: &World) {
        let (chance, speed, widest) = if world.is_upright() {
            (SOARS_HIGH.0, FLY_SPEED, f32::INFINITY)
        } else {
            (SOARS_HIGH.1, SOAR_SPEED, WIDE_SWAY)
        };
        let high_up = self.rng.unit() < chance;
        let part = if high_up { self.rng.range(SOAR.1, SOAR.2) } else { self.rng.range(SOAR.0, SOAR.1) };
        let (low, high) = world.walkway(None);
        let Some(flight) = &mut self.flight else {
            return;
        };
        let (from, to) = (flight.from, flight.to);
        let room = from.1.min(to.1) - (world.area.top + HEADROOM * world.scale());
        let (least, highest) = (flight.arc, from.1.min(to.1) - room * part);
        for _ in 0..40 {
            // Between the ground and a window, the top is not in the middle, so this comes closer each time.
            let top = (0..=32).map(|i| flight.at(i as f32 / 32.0).1).fold(f32::INFINITY, f32::min);
            flight.arc = (flight.arc + top - highest).max(least);
            if (top - highest).abs() < 0.5 {
                break;
            }
        }
        // It swings the furthest after a quarter and three quarters of the way.
        let (first, last) = (from.0 + (to.0 - from.0) * 0.25, from.0 + (to.0 - from.0) * 0.75);
        let (right, left) = ((high - first).min(last - low), (first - low).min(high - last));
        let most = flight.arc * widest;
        flight.sway = if right > left { right.clamp(0.0, most) } else { -left.clamp(0.0, most) };
        let points: Vec<_> = (0..=32).map(|i| flight.at(i as f32 / 32.0)).collect();
        let length: f32 = points.windows(2).map(|p| (p[1].0 - p[0].0).hypot(p[1].1 - p[0].1)).sum();
        self.duration = self.duration.max((length / (speed * world.scale())).min(LONGEST_LOOP));
    }

    pub(super) fn take_off(&mut self, to: (f32, f32), goal: Goal, world: &World) {
        let distance = (to.0 - self.x).hypot(to.1 - self.y);
        if (to.0 - self.x).abs() > 1.0 {
            self.faces_left = to.0 < self.x;
        }
        self.perch = None;
        let arc = (distance * 0.25).min(90.0 * world.scale());
        self.flight = Some(Flight { arc, ..Flight::direct((self.x, self.y), to, goal) });
        self.begin(Activity::Fly, (distance / (FLY_SPEED * world.scale())).max(0.45));
    }

    pub(super) fn update_flight(&mut self, world: &World) {
        let Some(flight) = &self.flight else {
            return self.fall((0.0, 0.0));
        };
        let (from, to, goal) = (flight.from, flight.to, flight.goal);
        let p = (self.elapsed / self.duration).min(1.0);
        let (mut x, y) = flight.at(ease(p));
        if flight.sway != 0.0 {
            // Its loop may go a little past the side, and it turns around on the way.
            // On a window it can stand closer to the side than on the ground.
            let (low, high) = world.walkway(None);
            x = x.clamp(low.min(from.0).min(to.0), high.max(from.0).max(to.0));
            if (x - self.x).abs() > 0.1 {
                self.faces_left = x < self.x;
            }
        }
        // Rounding must not put it below where it lands.
        (self.x, self.y) = (x, y.min(from.1.max(to.1)));
        if self.feather_is_loose && p >= FEATHER_COMES_LOOSE {
            self.feather_is_loose = false;
            self.lose_feather(world.scale());
        }
        // Do not leave through the top, unless the pet was dropped up there.
        let ceiling = (world.area.top + HEADROOM * world.scale()).min(from.1);
        self.y = self.y.max(ceiling);

        match goal {
            Goal::Pointer { steals, chases } => self.near_pointer(p, to, steals, chases, world),
            Goal::Land(Some(target)) if (self.ledge_check_due() || p >= 1.0) && !can_land(&target, to.0, world) => {
                self.fly_somewhere(world, Some(target.window));
            }
            _ if p < 1.0 => {}
            Goal::Land(perch) => self.land(perch, world),
            Goal::Note => {
                self.flight = None;
                self.begin_drag(world);
            }
        }
    }

    pub fn grab(&mut self) {
        self.perch = None;
        self.flight = None;
        self.trail.clear();
        self.begin(Activity::Held, f32::INFINITY);
    }

    pub fn drag_to(&mut self, x: f32, y: f32) {
        if !self.is_held() {
            return;
        }
        (self.x, self.y) = (x, y);
        self.trail.push_back((self.clock, x, y));
        while self.trail.len() > 1 && self.trail[0].0 < self.clock - THROW_WINDOW {
            self.trail.pop_front();
        }
    }

    /// Lets go. The pet keeps the speed of the recent mouse movement.
    pub fn release(&mut self, character: &Character) {
        if !self.is_held() {
            return;
        }
        let mut velocity = (0.0, 0.0);
        if let (Some(a), Some(b)) = (self.trail.front(), self.trail.back()) {
            let dt = (b.0 - a.0) as f32;
            if dt > 0.005 {
                velocity = ((b.1 - a.1) / dt, (b.2 - a.2) / dt);
            }
        }
        let speed = velocity.0.hypot(velocity.1);
        let limit = MAX_THROW_SPEED * character.scale;
        if speed > limit {
            velocity = (velocity.0 * limit / speed, velocity.1 * limit / speed);
        }
        self.fall(velocity);
    }

    pub(super) fn fall(&mut self, velocity: (f32, f32)) {
        self.perch = None;
        self.velocity = velocity;
        if velocity.0.abs() > 1.0 {
            self.faces_left = velocity.0 < 0.0;
        }
        self.begin(Activity::Fall, f32::INFINITY);
    }

    pub(super) fn update_fall(&mut self, dt: f32, world: &World) {
        let s = world.scale();
        if self.ledge_check_due() {
            self.fall_ledges = world.usable_ledges();
        }
        let before = self.y;
        self.velocity.1 += GRAVITY * s * dt;
        self.x += self.velocity.0 * dt;
        self.y += self.velocity.1 * dt;

        // Bounce off the sides and the top of the screen.
        let (low, high) = world.walkway(None);
        if self.x < low || self.x > high {
            self.x = self.x.clamp(low, high);
            self.velocity.0 *= -0.5;
            self.faces_left = self.velocity.0 < 0.0;
        }
        let ceiling = world.area.top + HEADROOM * s;
        if self.y < ceiling && self.velocity.1 < 0.0 {
            self.velocity.1 = 0.0;
        }

        let landing = self
            .fall_ledges
            .iter()
            .filter(|l| before <= l.y && l.y <= self.y && l.left <= self.x && self.x <= l.right)
            .min_by(|a, b| a.y.total_cmp(&b.y))
            .copied();
        if landing.is_some() || self.y >= world.area.ground {
            self.land(landing, world);
        } else if self.elapsed >= FALL_BEFORE_FLYING && world.character.has("fly") {
            self.fly_somewhere(world, None);
        }
    }

    pub(super) fn land(&mut self, perch: Option<Ledge>, world: &World) {
        self.flight = None;
        self.perch = perch;
        self.y = perch.map_or(world.area.ground, |l| l.y);
        let pause = self.rng.range(1.0, 4.0);
        self.begin(Activity::Idle, pause);
    }
}

/// From 0 to 1, slowly at both ends.
pub(super) fn ease(part: f32) -> f32 {
    part * part * (3.0 - 2.0 * part)
}

/// Whether that window is still where it was, and open at `x`.
fn can_land(target: &Ledge, x: f32, world: &World) -> bool {
    world
        .usable_ledges()
        .iter()
        .any(|l| l.window == target.window && !has_moved(l, target) && l.left <= x && x <= l.right)
}

pub(super) fn has_moved(now: &Ledge, before: &Ledge) -> bool {
    (now.origin - before.origin).abs() > STARTLE_DISTANCE || (now.y - before.y).abs() > STARTLE_DISTANCE
}
