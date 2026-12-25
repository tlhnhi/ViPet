//! The mouse pointer or a finger: watching it, petting, pokes, and running, riding or flying off with it.

use super::flight::{Flight, Goal, ease};
use super::world::HEADROOM;
use super::{Activity, Pet, World};
use crate::character::Character;
use crate::settings::Clingy;
use std::mem;

// Distances are in pixels at 100% display scaling, and are multiplied by the scale of the bird.
/// The pet watches a pointer that is this close.
const WATCH_DISTANCE: f32 = 320.0;
/// How far the pointer must rub over the pet to count as petting. Passing over it is not enough.
const PETTING_DISTANCE: f32 = 170.0;
/// How quickly rubbing is forgotten, in pixels per second.
const PETTING_FADE: f32 = 80.0;
/// Clicks within this many seconds of each other add up.
const POKE_MEMORY: f64 = 4.0;
const POKES_UNTIL_ANNOYED: u32 = 3;
/// Seconds after which a still pointer is no longer interesting, and after which the user seems away.
pub(super) const POINTER_IS_FRESH: f64 = 15.0;
/// A pointer that gets this far ahead shakes the pet off.
const RIDE_SLIP: f32 = 90.0;
/// A pointer that moves this far makes a pet that is flying to it change course.
const CHASE_DISTANCE: f32 = 40.0;
const MAX_CHASES: u32 = 3;
/// The theft is over after this many seconds and turns.
const STEAL_LEG: f32 = 1.3;
const STEAL_LEGS: u32 = 2;
/// How far the user must pull to get the pointer back, and how quickly pulling is forgotten.
const STRUGGLE_DISTANCE: f32 = 110.0;
const STRUGGLE_FADE: f32 = 60.0;
/// A pointer this far above the ground is at the taskbar. Higher up, it may be there to pet the pet.
const TASKBAR_REACH: f32 = 45.0;
/// It is still there until it goes this far up, so that a hand that trembles does not count as a new visit.
const TASKBAR_LEAVE: f32 = 85.0;
/// The chance that the pet wants to grab a pointer that comes to the taskbar.
const TEMPTATION: f32 = 0.8;
/// Closer than this, the user probably wants to pet or click the pet, so it does not start to run.
const CHASE_START: f32 = 100.0;
const RUN_SPEED: f32 = 220.0;
/// The pet gives up when the pointer gets this much further away than it has been.
const CHASE_ESCAPE: f32 = 120.0;
/// Seconds for a bird of 100%. A smaller one is slower and gets more, so that it can still cross the screen.
const LONGEST_CHASE: f32 = 10.0;
/// Seconds without a new chase after the pet had the pointer.
const CHASE_REST: f64 = 30.0;

impl Pet {
    /// Clicks should reach whatever is under a pet that sits on the pointer or is about to.
    pub fn lets_clicks_through(&self) -> bool {
        self.activity == Activity::Ride
            || self.activity == Activity::Fly && self.flight.as_ref().is_some_and(|f| matches!(f.goal, Goal::Pointer { .. }))
    }

    /// While the pet has the pointer, the place where it should be now.
    pub fn carries_pointer_to(&self) -> Option<(f32, f32)> {
        self.carried.filter(|_| self.activity == Activity::Steal)
    }

    /// Stops riding, stealing, chasing or flying to the pointer.
    pub fn let_go_of_pointer(&mut self) {
        self.carried = None;
        self.tempted = false;
        if self.activity == Activity::Chase {
            self.begin(Activity::Idle, 0.4);
        }
        if self.activity == Activity::Steal || self.lets_clicks_through() {
            self.flight = None;
            self.fall((0.0, 0.0));
        }
    }

    /// Reacts to a click.
    pub fn poke(&mut self, character: &Character) {
        if !self.is_standing() || self.is_outside() {
            return;
        }
        if self.clock - self.last_poke > POKE_MEMORY {
            self.pokes = 0;
        }
        self.pokes += 1;
        self.last_poke = self.clock;
        self.petting = 0.0;
        if self.activity == Activity::Annoyed {
            return; // Already making its point.
        }
        self.face_pointer(character.scale);
        if self.pokes >= POKES_UNTIL_ANNOYED {
            self.pokes = 0;
            self.perform(Activity::Annoyed, 3.0, character);
        } else {
            self.perform(Activity::Surprised, 1.0, character);
        }
        self.speak(character);
    }

    /// Turns to the pointer, unless it is right above or below.
    pub(super) fn face_pointer(&mut self, scale: f32) {
        if let Some((x, _)) = self.pointer
            && (x - self.x).abs() > 20.0 * scale
        {
            self.faces_left = x < self.x;
        }
    }

    /// Follows the pointer with its eyes, and notices petting.
    pub(super) fn notice_pointer(&mut self, dt: f32, world: &World) {
        let s = world.scale();
        self.petting = (self.petting - PETTING_FADE * s * dt).max(0.0);
        let before = mem::replace(&mut self.pointer, world.pointer);
        let Some(pointer) = world.pointer else {
            (self.looks_up, self.pointer_low) = (false, false);
            return self.let_go_of_pointer();
        };
        let before = before.unwrap_or(pointer);
        let moved = (pointer.0 - before.0).hypot(pointer.1 - before.1);
        if moved > 0.0 {
            self.pointer_moved_at = self.clock;
        }
        let (dx, dy) = (pointer.0 - self.x, pointer.1 - self.y);

        let on_pet = dx.abs() < 42.0 * s && (-100.0 * s..0.0).contains(&dy);
        if self.is_standing() && on_pet && !self.is_outside() {
            // Capped, so that one fast sweep is not mistaken for petting.
            self.petting += moved.min(60.0 * s);
        }
        if self.petting >= PETTING_DISTANCE * s {
            self.petting = 0.0;
            self.pokes = 0;
            if self.activity == Activity::Happy {
                // Keep going for as long as the petting does.
                let cycle = world.character.animation(self.animation(world.character)).seconds();
                self.duration = ((self.elapsed / cycle).ceil() + 1.0) * cycle;
            } else {
                self.perform(Activity::Happy, 2.0, world.character);
            }
        }

        let near = dx.hypot(dy + 50.0 * s) < WATCH_DISTANCE * s;
        let watching = near && self.clock - self.pointer_moved_at < 3.0 && self.activity == Activity::Idle;
        if watching {
            self.face_pointer(s);
        }
        self.looks_up = watching && dy < -130.0 * s;

        let was_low = self.pointer_low;
        self.pointer_low = world.pointer_is_low(if was_low { TASKBAR_LEAVE } else { TASKBAR_REACH });
        if self.pointer_low != was_low {
            self.tempted = self.pointer_low
                && self.clingy != Clingy::Off
                && self.clock - self.last_catch > CHASE_REST
                && self.rng.unit() < TEMPTATION;
        }
    }

    /// Whether the pet should run at the pointer now. Naps and reactions to the user come first.
    pub(super) fn wants_to_chase(&self, world: &World) -> bool {
        self.tempted
            && !self.paused
            && self.perch.is_none()
            && matches!(
                self.activity,
                Activity::Idle | Activity::Walk | Activity::Follow | Activity::Hop | Activity::Preen
                    | Activity::Sing | Activity::Play
            )
            && (world.character.has("chase") || world.character.has("walk"))
            && !world.pointer_busy
            && self.clock - self.pointer_moved_at < POINTER_IS_FRESH
            && world.pointer.is_some_and(|(x, _)| (x - self.x).abs() > CHASE_START * world.scale())
    }

    pub(super) fn update_chase(&mut self, dt: f32, world: &World) {
        let s = world.scale();
        self.y = world.area.ground;
        let Some(pointer) = world.pointer else {
            return self.let_go_of_pointer();
        };
        let distance = (pointer.0 - self.x).abs();
        self.closest = self.closest.min(distance);
        let escaped = !self.pointer_low || distance > self.closest + CHASE_ESCAPE * s;
        if escaped || world.pointer_busy || self.elapsed >= LONGEST_CHASE * world.character.display_scale / s {
            return self.begin(Activity::Idle, 1.5);
        }
        self.faces_left = pointer.0 < self.x;
        let ahead = if self.faces_left { -1.0 } else { 1.0 };
        let (low, high) = world.walkway(None);
        // Stops where the beak reaches the pointer, or at the side of the screen, where the head still does.
        let missing = (distance - world.grip(false).0.max(0.0)).max(0.0);
        let goal = (self.x + missing * ahead).clamp(low, high);
        let run = RUN_SPEED * s * dt;
        self.x += (goal - self.x).clamp(-run, run);
        if self.x == goal {
            self.begin_theft(pointer, world);
            // Up from the taskbar at once: clicks must only hit the pet from now on.
            self.hug.1 = self.hug.1.min(world.grip(self.faces_left).1 / 2.0);
            self.carry_pointer();
        }
    }

    /// Flies to the pointer to take it or to sit on it. `chases` is how often it has moved away so far.
    pub(super) fn fly_to_pointer(&mut self, world: &World, steals: bool, chases: u32) {
        let left = world.pointer.is_some_and(|(x, _)| x < self.x);
        let target = if steals { world.pointer_hug(left) } else { world.pointer_seat() };
        match target {
            Some(to) if chases <= MAX_CHASES => {
                self.take_off(to, Goal::Pointer { steals, chases }, world);
                if steals {
                    self.faces_left = left; // Beak first, even when it starts right beside the pointer.
                }
            }
            _ => self.fly_somewhere(world, None),
        }
    }

    /// On the way to `to`, where the pointer was, with this part of the way done.
    pub(super) fn near_pointer(&mut self, part: f32, to: (f32, f32), steals: bool, chases: u32, world: &World) {
        // Look again near the end, when the pointer's new place matters.
        if part >= 0.6 {
            let target = if steals { world.pointer_hug(self.faces_left) } else { world.pointer_seat() };
            let near = target.is_some_and(|s| (s.0 - to.0).hypot(s.1 - to.1) <= CHASE_DISTANCE * world.scale());
            if !near {
                return self.fly_to_pointer(world, steals, chases + 1);
            }
        }
        if part < 1.0 {
            return;
        }
        self.flight = None;
        if !steals {
            let seconds = self.rng.range(4.0, 8.0);
            return self.begin(Activity::Ride, seconds);
        }
        match world.pointer {
            Some(pointer) if !world.pointer_busy => self.begin_theft(pointer, world),
            _ => self.fly_somewhere(world, None),
        }
    }

    pub(super) fn begin_theft(&mut self, pointer: (f32, f32), world: &World) {
        self.last_catch = self.clock;
        self.hug = (pointer.0 - self.x, pointer.1 - self.y);
        self.carried = Some(pointer);
        self.struggle = 0.0;
        self.legs = 0;
        self.steal_leg(world);
    }

    fn carry_pointer(&mut self) {
        self.carried = Some(((self.x + self.hug.0).round(), (self.y + self.hug.1).round()));
    }

    /// Chooses the next place to run to with the pointer.
    pub(super) fn steal_leg(&mut self, world: &World) {
        let s = world.scale();
        let (low, high) = world.walkway(None);
        let away = self.rng.range(180.0, 420.0) * s;
        // Straight on at first if there is room, otherwise towards the side with more room.
        let ahead = if self.faces_left { self.x - low } else { high - self.x };
        let straight_on = self.legs == 0 && ahead >= 180.0 * s;
        let left = if straight_on { self.faces_left } else { self.x - low > high - self.x };
        let x = if left { self.x - away } else { self.x + away }.clamp(low, high);
        let top = world.area.top + HEADROOM * s;
        let y = (self.y + self.rng.range(-160.0, 160.0) * s).clamp(top, world.area.ground.max(top));
        if left != self.faces_left {
            self.faces_left = left;
            self.hug.0 = -self.hug.0; // The pointer stays in the beak as the pet turns.
            self.carry_pointer();
        }
        self.flight = Some(Flight::direct((self.x, self.y), (x, y), Goal::Land(None)));
        self.legs += 1;
        // `begin` would restart the sound.
        self.activity = Activity::Steal;
        self.duration = STEAL_LEG;
        self.elapsed = 0.0;
        self.next_sound = if self.legs == 1 { 0.0 } else { f32::INFINITY };
    }

    pub(super) fn update_theft(&mut self, dt: f32, world: &World) {
        let s = world.scale();
        let (Some(put), Some(flight), Some(pointer)) = (self.carried, &self.flight, world.pointer) else {
            return self.let_go_of_pointer();
        };
        let (from, to) = (flight.from, flight.to);
        // Any difference from where the pointer was put is the user pulling. Rounding is not.
        let pull = (pointer.0 - put.0).hypot(pointer.1 - put.1);
        self.struggle = (self.struggle - STRUGGLE_FADE * s * dt).max(0.0) + if pull > 1.5 { pull } else { 0.0 };
        if world.pointer_busy || self.struggle > STRUGGLE_DISTANCE * s {
            self.last_theft = self.clock;
            return self.let_go_of_pointer();
        }
        let p = (self.elapsed / self.duration).min(1.0);
        let eased = ease(p);
        self.x = from.0 + (to.0 - from.0) * eased;
        self.y = from.1 + (to.1 - from.1) * eased;
        let settle = 1.0 - (-14.0 * dt).exp();
        let grip = world.grip(self.faces_left);
        self.hug.0 += (grip.0 - self.hug.0) * settle;
        self.hug.1 += (grip.1 - self.hug.1) * settle;
        self.carry_pointer();
        if p >= 1.0 {
            if self.legs < STEAL_LEGS {
                return self.steal_leg(world);
            }
            self.last_theft = self.clock;
            self.carried = None;
            self.fly_somewhere(world, None);
        }
    }

    pub(super) fn update_ride(&mut self, dt: f32, world: &World) {
        let Some(seat) = world.pointer_seat() else {
            return self.fly_somewhere(world, None);
        };
        let (dx, dy) = (seat.0 - self.x, seat.1 - self.y);
        if dx.hypot(dy) > RIDE_SLIP * world.scale() {
            return self.fall((0.0, 0.0));
        }
        // Trails the pointer slightly, which looks softer than sticking to it.
        let catch_up = 1.0 - (-18.0 * dt).exp();
        self.x += dx * catch_up;
        self.y += dy * catch_up;
        if self.elapsed >= self.duration {
            self.fly_somewhere(world, None);
        }
    }
}
