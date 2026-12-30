//! Decides what the pet does. Knows nothing about Windows or Android, so it can be tested.
//!
//! This file has the pet itself and its life on the ground. Its other habits are in `flight`,
//! `pointer` and `notes`, and `world` is what it sees.

mod flight;
mod notes;
mod pointer;
mod rng;
mod world;
#[cfg(test)]
mod tests;

pub use rng::Rng;
pub use world::{NOTE_WIDTH, PANEL_WIDTH, World};

use crate::character::Character;
use crate::scenery::{Area, Ledge};
use crate::settings::Clingy;
use flight::{Flight, has_moved};
use pointer::POINTER_IS_FRESH;
use std::collections::VecDeque;
use std::mem;

/// How much the pet wants to fly, compared with the other activities in `choose_next`.
const FLYING: f32 = 30.0;
/// The same on a screen that is higher than it is wide, where there is little ground to walk on.
const FLYING_UPRIGHT: f32 = 45.0;
// Pixels at 100% display scaling.
const HOP_LENGTH: f32 = 30.0;
const HOP_HEIGHT: f32 = 16.0;
/// Seconds between looks at the windows, while the pet depends on one.
const LEDGE_CHECK: f64 = 0.15;
/// The chance of a feather at a takeoff or while preening.
const MILD_SHEDDING: f32 = 0.25;
const USER_IS_AWAY: f64 = 90.0;
const SECONDS_BETWEEN_THEFTS: f64 = 90.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Activity {
    Idle,
    Walk,
    /// Walking towards the pointer.
    Follow,
    /// Running at a pointer near the taskbar, to grab it with the beak.
    Chase,
    Hop,
    Sleep,
    Preen,
    Sing,
    Play,
    Happy,
    Surprised,
    Annoyed,
    /// Walking out past the side of the screen to get a note.
    Fetch,
    /// Walking backwards into the screen, pulling the note.
    Drag,
    /// Walking back into the screen without a note.
    Return,
    /// Presenting the note.
    Note,
    Fly,
    Fall,
    Held,
    /// Flying around with the pointer.
    Steal,
    /// Sitting on the pointer.
    Ride,
}

/// Something for the rest of the app to show or play.
#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    /// See `Character::sound`.
    Sound(&'static str, f32),
    Feather { x: f32, y: f32 },
    /// The pet starts to pull a note, see `pulls_note` and `Character::note`.
    Note { text: f32 },
    /// The same with the news that `has_news` is about.
    News,
}

pub struct Pet {
    /// Centre of the pet, in screen pixels.
    pub x: f32,
    /// Height of the pet's feet, not counting hops.
    pub y: f32,
    pub faces_left: bool,
    pub activity: Activity,
    /// Seconds since the current activity began.
    pub elapsed: f32,
    duration: f32,
    /// The window the pet stands on, or `None` for the ground.
    perch: Option<Ledge>,
    flight: Option<Flight>,
    velocity: (f32, f32),
    /// Seconds since the start. An f32 would become too coarse after a few days.
    clock: f64,
    next_ledge_check: f64,
    fall_ledges: Vec<Ledge>,
    /// Recent positions while held: time, x, y.
    trail: VecDeque<(f64, f32, f32)>,
    pointer: Option<(f32, f32)>,
    pointer_moved_at: f64,
    /// How far the pointer has rubbed over the pet recently.
    petting: f32,
    pokes: u32,
    last_poke: f64,
    looks_up: bool,
    pub clingy: Clingy,
    /// Loses feathers also when `clingy` is off, as often as with Mild. For phones, which have no pointer.
    pub sheds: bool,
    /// It falls a little later in this flight.
    feather_is_loose: bool,
    paused: bool,
    next_sound: f32,
    last_note: f64,
    /// The side of the screen that the note comes from.
    note_from_left: bool,
    /// It gets news, not a note of its own.
    brings_news: bool,
    /// There is something to tell the user, so the pet gets it as soon as it can, also when `clingy` is off.
    pub has_news: bool,
    /// How far from that side the pet pulls it.
    note_pull: f32,
    /// Past the side of the screen, at least in part, while it gets a note.
    outside: bool,
    last_theft: f64,
    /// When the pet last got hold of the pointer.
    last_catch: f64,
    /// The pointer is near the taskbar.
    pointer_low: bool,
    /// The pet wants to grab that pointer.
    tempted: bool,
    /// How close the pet has been to the pointer in this chase.
    closest: f32,
    /// Where the stolen pointer should be, relative to the feet.
    hug: (f32, f32),
    /// Where the stolen pointer was last put.
    carried: Option<(f32, f32)>,
    struggle: f32,
    legs: u32,
    events: Vec<Event>,
    rng: Rng,
}

impl Pet {
    pub fn new(area: &Area, character: &Character, mut rng: Rng) -> Self {
        let margin = character.width as f32 / 2.0;
        let x = rng.range(area.left + margin, (area.right - margin).max(area.left + margin));
        let faces_left = rng.unit() < 0.5;
        Self {
            x,
            y: area.ground,
            faces_left,
            activity: Activity::Idle,
            elapsed: 0.0,
            duration: 2.0,
            perch: None,
            flight: None,
            velocity: (0.0, 0.0),
            clock: 0.0,
            next_ledge_check: 0.0,
            fall_ledges: Vec::new(),
            trail: VecDeque::new(),
            pointer: None,
            pointer_moved_at: f64::NEG_INFINITY,
            petting: 0.0,
            pokes: 0,
            last_poke: f64::NEG_INFINITY,
            looks_up: false,
            clingy: Clingy::default(),
            sheds: false,
            feather_is_loose: false,
            paused: false,
            next_sound: 0.0,
            last_note: 0.0,
            note_from_left: false,
            brings_news: false,
            has_news: false,
            note_pull: 0.0,
            outside: false,
            last_theft: 0.0,
            last_catch: f64::NEG_INFINITY,
            pointer_low: false,
            tempted: false,
            closest: 0.0,
            hug: (0.0, 0.0),
            carried: None,
            struggle: 0.0,
            legs: 0,
            events: Vec::new(),
            rng,
        }
    }

    pub fn animation(&self, character: &Character) -> &'static str {
        match self.activity {
            Activity::Idle | Activity::Ride if self.looks_up && character.has("look_up") => "look_up",
            Activity::Idle | Activity::Ride => "idle",
            Activity::Walk | Activity::Follow | Activity::Fetch | Activity::Drag | Activity::Return => "walk",
            Activity::Chase if character.has("chase") => "chase",
            Activity::Chase => "walk",
            Activity::Hop if character.has("hop") => "hop",
            Activity::Hop => "walk",
            Activity::Sleep => "sleep",
            Activity::Preen => "preen",
            Activity::Sing => "sing",
            Activity::Play => "play",
            Activity::Happy | Activity::Note => "happy",
            Activity::Surprised => "surprised",
            Activity::Annoyed => "annoyed",
            Activity::Steal if character.has("carry") => "carry",
            Activity::Fly | Activity::Steal => "fly",
            Activity::Fall if character.has("fall") => "fall",
            Activity::Fall | Activity::Held => "held",
        }
    }

    /// The animation to show now, and which of its frames.
    pub fn picture(&self, character: &Character) -> (&'static str, usize) {
        let name = self.animation(character);
        let animation = character.animation(name);
        let mut step = animation.step_at(self.elapsed * self.haste());
        if self.activity == Activity::Drag {
            step = animation.sequence.len() - 1 - step; // It walks backwards.
        }
        (name, animation.sequence[step])
    }

    /// Height of the feet on the screen, including hops.
    pub fn feet(&self, character: &Character) -> f32 {
        if self.activity != Activity::Hop {
            return self.y;
        }
        let p = (self.elapsed / self.hop_seconds(character)).fract();
        self.y - HOP_HEIGHT * character.scale * 4.0 * p * (1.0 - p)
    }

    fn hop_seconds(&self, character: &Character) -> f32 {
        if character.has("hop") { character.animation("hop").seconds() } else { 0.4 }
    }

    /// Starts a standing activity that lasts a whole number of animation cycles.
    fn perform(&mut self, activity: Activity, cycles: f32, character: &Character) {
        self.begin(activity, 0.0);
        let name = self.animation(character);
        let cycle = if character.has(name) { character.animation(name).seconds() } else { 1.0 };
        self.duration = cycle * cycles;
    }

    fn is_standing(&self) -> bool {
        !matches!(self.activity, Activity::Fly | Activity::Fall | Activity::Held | Activity::Steal | Activity::Ride)
    }

    pub fn is_held(&self) -> bool {
        self.activity == Activity::Held
    }

    fn begin(&mut self, activity: Activity, duration: f32) {
        self.activity = activity;
        self.duration = duration;
        self.elapsed = 0.0;
        self.next_ledge_check = self.clock;
        self.next_sound = 0.0;
    }

    pub fn take_events(&mut self) -> Vec<Event> {
        mem::take(&mut self.events)
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// A paused pet naps where it is. It can still be petted and moved.
    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
        self.let_go_of_pointer();
        self.drop_note();
        if self.is_standing() && self.activity != Activity::Return {
            self.begin(Activity::Idle, 0.4);
        }
    }

    /// Makes the sound that goes with the current activity.
    fn speak(&mut self, character: &Character) {
        let cycle = |name: &str, cycles: f32| character.animation(name).seconds() * cycles;
        let (name, repeat) = match self.activity {
            Activity::Sing => ("sing", cycle("sing", 1.0)),
            Activity::Happy => ("happy", cycle("happy", 2.0)),
            Activity::Surprised => ("surprised", f32::INFINITY),
            Activity::Annoyed => ("annoyed", f32::INFINITY),
            Activity::Held => ("held", f32::INFINITY),
            Activity::Note | Activity::Ride | Activity::Steal | Activity::Chase => ("chirp", f32::INFINITY),
            _ => return,
        };
        // A little early is fine; the end of an activity must not start another phrase.
        if self.elapsed >= self.next_sound && self.elapsed + 0.05 < self.duration {
            self.next_sound += repeat;
            let variant = self.rng.unit();
            self.events.push(Event::Sound(name, variant));
        }
    }

    /// Loses a feather, with this chance.
    fn shed(&mut self, chance: f32, scale: f32) {
        if (self.sheds || self.clingy != Clingy::Off) && self.rng.unit() < chance {
            // From the ground it would be down at once, and a phone has no windows to fly from.
            if self.sheds && self.activity == Activity::Fly {
                self.feather_is_loose = true;
            } else {
                self.lose_feather(scale);
            }
        }
    }

    fn lose_feather(&mut self, scale: f32) {
        self.events.push(Event::Feather { x: self.x, y: self.y - 45.0 * scale });
    }

    pub fn update(&mut self, dt: f32, world: &World) {
        self.clock += dt as f64;
        self.elapsed += dt;
        self.notice_pointer(dt, world);
        if self.can_get_news(world) {
            self.fetch_note(true, world);
        }
        match self.activity {
            Activity::Held => {}
            Activity::Fly => self.update_flight(world),
            Activity::Fall => self.update_fall(dt.min(0.05), world),
            Activity::Ride => self.update_ride(dt, world),
            Activity::Steal => self.update_theft(dt, world),
            Activity::Fetch | Activity::Drag | Activity::Return => self.update_fetching(dt, world),
            _ => self.update_standing(dt, world),
        }
        self.speak(world.character);
    }

    fn ledge_check_due(&mut self) -> bool {
        let due = self.clock >= self.next_ledge_check;
        if due {
            self.next_ledge_check = self.clock + LEDGE_CHECK;
        }
        due
    }

    fn update_standing(&mut self, dt: f32, world: &World) {
        if self.wants_to_chase(world) {
            self.tempted = false; // One try for each visit to the taskbar.
            self.closest = f32::INFINITY;
            self.begin(Activity::Chase, f32::INFINITY);
        }
        if self.activity == Activity::Chase {
            return self.update_chase(dt, world);
        }
        if let Some(old) = self.perch {
            if self.ledge_check_due() {
                let edges: Vec<_> = (world.ledges)().into_iter().filter(|l| l.window == old.window).collect();
                if edges.iter().any(|l| has_moved(l, &old)) {
                    return self.fly_somewhere(world, Some(old.window));
                }
                let usable = world.usable_ledges();
                let Some(edge) =
                    usable.iter().find(|l| l.window == old.window && l.left <= self.x && self.x <= l.right)
                else {
                    // The window closed, or another one now covers this spot.
                    return self.fall((0.0, 0.0));
                };
                self.perch = Some(*edge);
                self.y = edge.y;
            }
        } else {
            self.y = world.area.ground;
        }

        if self.activity == Activity::Follow {
            let Some((x, _)) = world.pointer else {
                return self.begin(Activity::Idle, 1.0);
            };
            let distance = x - self.x;
            if distance.abs() < 45.0 * world.scale() {
                return self.perform(Activity::Idle, 1.0, world.character);
            }
            self.faces_left = distance < 0.0;
        }
        let speed = match self.activity {
            Activity::Walk | Activity::Follow => world.character.walk_speed,
            Activity::Hop => HOP_LENGTH * world.scale() / self.hop_seconds(world.character),
            _ => 0.0,
        };
        self.x += speed * dt * if self.faces_left { -1.0 } else { 1.0 };
        let (low, high) = world.walkway(self.perch);
        if self.x <= low {
            self.x = low;
            self.faces_left = false;
        } else if self.x >= high {
            self.x = high;
            self.faces_left = true;
        }
        if self.activity == Activity::Follow && (self.x == low || self.x == high) {
            self.elapsed = self.duration; // The pointer is out of reach from here.
        }
        if self.elapsed >= self.duration {
            self.choose_next(world);
        }
    }

    fn choose_next(&mut self, world: &World) {
        if self.activity == Activity::Annoyed {
            self.fly_somewhere(world, self.perch.map(|l| l.window));
            return self.shed(1.0, world.scale());
        }
        // Always pause between activities, so that changes look natural.
        if self.activity != Activity::Idle {
            let pause = self.rng.range(1.5, 6.0);
            return self.begin(Activity::Idle, pause);
        }
        let c = world.character;
        if self.paused {
            let rest = if c.has("sleep") { Activity::Sleep } else { Activity::Idle };
            return self.begin(rest, f32::INFINITY);
        }
        // Follow, ride, steal, note; the chance of loose feathers; seconds between notes.
        let ([follow, ride, steal, note], loose, note_gap) = match self.clingy {
            Clingy::Off => ([0.0; 4], if self.sheds { MILD_SHEDDING } else { 0.0 }, f64::INFINITY),
            Clingy::Mild => ([13.0, 3.0, 0.0, 3.0], MILD_SHEDDING, 180.0),
            Clingy::Needy => ([22.0, 6.0, 7.0, 7.0], 0.5, 60.0),
        };
        let still_for = self.clock - self.pointer_moved_at;
        let fresh = still_for < POINTER_IS_FRESH;
        // Without a pointer there is no telling, and a phone that is on is in use.
        let user_is_away = world.pointer.is_some() && still_for > USER_IS_AWAY;
        let follows = fresh
            && world.pointer.is_some_and(|(x, _)| {
                (world.area.left..=world.area.right).contains(&x) && (x - self.x).abs() > 80.0 * world.scale()
            });
        let rides = fresh && c.has("fly") && world.pointer_seat().is_some();
        // Not while the mouse is in use, and not again and again.
        let steals = fresh
            && c.has("fly")
            && still_for > 1.0
            && !world.pointer_busy
            && self.clock - self.last_theft > SECONDS_BETWEEN_THEFTS
            && world.pointer.is_some_and(|(x, _)| world.pointer_hug(x < self.x).is_some());
        let (needed, room) = world.note_room(NOTE_WIDTH);
        let writes = self.perch.is_none()
            && !c.notes.is_empty()
            && needed <= room
            && self.clock - self.last_note > note_gap;
        // Each number is the chance of that activity, relative to the others.
        let choices = [
            (Activity::Walk, if c.has("walk") { 26.0 } else { 0.0 }),
            (Activity::Follow, if follows && c.has("walk") { follow } else { 0.0 }),
            (Activity::Hop, 11.0),
            (Activity::Fly, if !c.has("fly") { 0.0 } else if world.is_upright() { FLYING_UPRIGHT } else { FLYING }),
            (Activity::Ride, if rides { ride } else { 0.0 }),
            (Activity::Steal, if steals { steal } else { 0.0 }),
            (Activity::Note, if writes { note } else { 0.0 }),
            (Activity::Sleep, if !c.has("sleep") { 0.0 } else if user_is_away { 24.0 } else { 6.0 }),
            (Activity::Preen, if c.has("preen") { 11.0 } else { 0.0 }),
            (Activity::Sing, if c.has("sing") { 8.0 } else { 0.0 }),
            (Activity::Play, if c.has("play") { 8.0 } else { 0.0 }),
            (Activity::Idle, 6.0),
        ];
        let mut roll = self.rng.unit() * choices.iter().map(|(_, weight)| weight).sum::<f32>();
        let mut choice = Activity::Idle;
        for (activity, weight) in choices {
            if roll < weight {
                choice = activity;
                break;
            }
            roll -= weight;
        }
        match choice {
            Activity::Fly => {
                self.fly_somewhere(world, None);
                return self.shed(loose, world.scale());
            }
            Activity::Ride => return self.fly_to_pointer(world, false, 0),
            Activity::Steal => {
                self.last_theft = self.clock;
                return self.fly_to_pointer(world, true, 0);
            }
            Activity::Note => return self.fetch_note(false, world),
            Activity::Hop => {
                let hops = self.rng.range(2.0, 7.0).floor();
                self.begin(Activity::Hop, hops * self.hop_seconds(c));
            }
            Activity::Preen | Activity::Play => {
                let cycles = self.rng.range(1.0, 4.0).floor();
                self.perform(choice, cycles, c);
                if choice == Activity::Preen {
                    self.shed(loose, world.scale());
                }
            }
            Activity::Sing => {
                let cycles = self.rng.range(3.0, 7.0).floor();
                self.perform(choice, cycles, c);
            }
            _ => {
                let (shortest, longest) = match choice {
                    Activity::Walk => (2.0, 10.0),
                    Activity::Follow => (4.0, 10.0),
                    Activity::Sleep => (20.0, 60.0),
                    _ => (2.0, 6.0),
                };
                let seconds = self.rng.range(shortest, longest);
                self.begin(choice, seconds);
            }
        }
        if matches!(self.activity, Activity::Walk | Activity::Hop) && self.rng.unit() < 0.45 {
            self.faces_left = !self.faces_left;
        }
    }

    /// How long the app may sleep before something visible can change.
    pub fn next_update_in(&self, character: &Character) -> f32 {
        if !self.is_standing()
            || self.is_fetching()
            || matches!(self.activity, Activity::Walk | Activity::Follow | Activity::Chase | Activity::Hop)
        {
            return 1.0 / 60.0;
        }
        let fps = character.animation(self.animation(character)).fps;
        let next_frame = ((self.elapsed * fps).floor() + 1.0) / fps - self.elapsed;
        let mut wait = next_frame.min(self.duration - self.elapsed);
        if self.perch.is_some() {
            wait = wait.min((self.next_ledge_check - self.clock) as f32);
        }
        wait.max(0.005)
    }
}
