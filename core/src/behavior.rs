//! Decides what the pet does. Knows nothing about Windows or Android, so it can be tested.

use crate::character::Character;
use crate::scenery::{Area, Ledge};
use crate::settings::Clingy;
use std::collections::VecDeque;
use std::f32::consts::PI;
use std::mem;

// Distances are in pixels at 100% display scaling, and are multiplied by the display scale.
const FLY_SPEED: f32 = 330.0;
/// How much the pet wants to fly, compared with the other activities in `choose_next`.
const FLYING: f32 = 30.0;
/// The same on a screen that is higher than it is wide, where there is little ground to walk on.
const FLYING_UPRIGHT: f32 = 45.0;
/// How much of the height above it the pet uses there, at least and at most.
const SOAR: (f32, f32) = (0.35, 0.95);
const GRAVITY: f32 = 1800.0;
const MAX_THROW_SPEED: f32 = 2200.0;
const HOP_LENGTH: f32 = 30.0;
const HOP_HEIGHT: f32 = 16.0;
/// Space needed above a ledge, so that the pet's head stays on the screen.
const HEADROOM: f32 = 90.0;
/// Closest the pet's centre gets to the end of a ledge.
const LEDGE_MARGIN: f32 = 24.0;
const MIN_LEDGE_WIDTH: f32 = 120.0;
/// A window that shifts further than this startles the pet, in screen pixels.
const STARTLE_DISTANCE: f32 = 3.0;
/// Seconds of falling before the pet remembers that it has wings.
const FALL_BEFORE_FLYING: f32 = 0.35;
/// Seconds between looks at the windows, while the pet depends on one.
const LEDGE_CHECK: f64 = 0.15;
const THROW_WINDOW: f64 = 0.1;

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
const POINTER_IS_FRESH: f64 = 15.0;
const USER_IS_AWAY: f64 = 90.0;
/// The feet stay this far above the tip of the pointer.
const RIDE_GAP: f32 = 6.0;
/// A pointer that gets this far ahead shakes the pet off.
const RIDE_SLIP: f32 = 90.0;
/// A pointer that moves this far makes a pet that is flying to it change course.
const CHASE_DISTANCE: f32 = 40.0;
const MAX_CHASES: u32 = 3;
/// Where a character without a `carry` animation holds a stolen pointer: this far above its feet.
const HUG_HEIGHT: f32 = 44.0;
/// The theft is over after this many seconds and turns.
const STEAL_LEG: f32 = 1.3;
const STEAL_LEGS: u32 = 2;
/// How far the user must pull to get the pointer back, and how quickly pulling is forgotten.
const STRUGGLE_DISTANCE: f32 = 110.0;
const STRUGGLE_FADE: f32 = 60.0;
const SECONDS_BETWEEN_THEFTS: f64 = 90.0;

/// A pointer this far above the ground is at the taskbar. Higher up, it may be there to pet the pet.
const TASKBAR_REACH: f32 = 45.0;
/// How far below the ground the taskbar goes at most.
const TASKBAR_HEIGHT: f32 = 60.0;
/// It is still there until it goes this far up, so that a hand that trembles does not count as a new visit.
const TASKBAR_LEAVE: f32 = 85.0;
/// The chance that the pet wants to grab a pointer that comes to the taskbar.
const TEMPTATION: f32 = 0.8;
/// Closer than this, the user probably wants to pet or click the pet, so it does not start to run.
const CHASE_START: f32 = 100.0;
const RUN_SPEED: f32 = 220.0;
/// The pet gives up when the pointer gets this much further away than it has been.
const CHASE_ESCAPE: f32 = 120.0;
const LONGEST_CHASE: f32 = 10.0;
/// Seconds without a new chase after the pet had the pointer.
const CHASE_REST: f64 = 30.0;

pub const NOTE_WIDTH: f32 = 164.0;
/// How far in front of the pet's centre the beak holds a note, as a part of the frame width.
const NOTE_HOLD: f32 = 0.22;
/// The pet walks out to get a note when the side of the screen is this close, and flies otherwise.
const WALK_OUT_DISTANCE: f32 = 260.0;
/// Seconds out of sight while it picks up the note.
const PICK_UP: f32 = 0.8;

/// Small xorshift generator; the pet does not need a random-number crate.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    /// From 0.0 up to, but not including, 1.0.
    fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }

    fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }
}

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
    /// The name of the sound, and a number from 0.0 to 1.0 to choose a variant with.
    Sound(&'static str, f32),
    Feather { x: f32, y: f32 },
    /// The pet starts to pull a note, see `pulls_note`. The number chooses the text.
    Note { text: f32 },
}


struct Flight {
    from: (f32, f32),
    to: (f32, f32),
    /// The window to land on, or `None` for the ground.
    perch: Option<Ledge>,
    /// Set when flying to the pointer: how often it has moved away so far.
    chases: Option<u32>,
    /// It means to take the pointer, not to sit on it.
    steals: bool,
    /// It leaves the screen to get a note.
    fetches: bool,
    arc: f32,
    /// How far it swings to one side on the way up and to the other on the way down.
    sway: f32,
}

impl Flight {
    /// Where the pet is after this part of the way, from 0 to 1.
    fn at(&self, part: f32) -> (f32, f32) {
        let (from, to) = (self.from, self.to);
        (
            from.0 + (to.0 - from.0) * part + self.sway * (2.0 * PI * part).sin(),
            from.1 + (to.1 - from.1) * part - self.arc * (part * PI).sin(),
        )
    }
}

/// What the pet can see around it. `ledges` is called only when the pet needs it.
pub struct World<'a> {
    pub area: Area,
    pub character: &'a Character,
    /// The mouse pointer or a finger, in screen pixels. `None` when nothing points at the screen,
    /// as on a phone that nobody touches.
    pub pointer: Option<(f32, f32)>,
    /// A mouse button is down.
    pub pointer_busy: bool,
    pub ledges: &'a dyn Fn() -> Vec<Ledge>,
}

impl World<'_> {
    fn scale(&self) -> f32 {
        self.character.display_scale
    }

    /// Higher than wide, as a phone or a monitor on its side.
    fn is_upright(&self) -> bool {
        self.area.ground - self.area.top > self.area.right - self.area.left
    }

    /// Ledges on this monitor that are wide enough and have room for the pet.
    fn usable_ledges(&self) -> Vec<Ledge> {
        let (area, s) = (self.area, self.scale());
        (self.ledges)()
            .into_iter()
            .map(|l| Ledge { left: l.left.max(area.left), right: l.right.min(area.right), ..l })
            .filter(|l| l.right - l.left >= MIN_LEDGE_WIDTH * s)
            .filter(|l| l.y >= area.top + HEADROOM * s && l.y <= area.ground - 30.0 * s)
            .collect()
    }

    /// How far left and right the pet's centre may go while standing.
    fn walkway(&self, perch: Option<Ledge>) -> (f32, f32) {
        let (left, right, margin) = match perch {
            Some(l) => (l.left, l.right, LEDGE_MARGIN * self.scale()),
            // Half a frame keeps the whole bird on the screen.
            None => (self.area.left, self.area.right, self.character.width as f32 / 2.0),
        };
        (left + margin, (right - margin).max(left + margin))
    }

    /// Distance from the pet's centre to the note it pulls.
    fn note_hold(&self) -> f32 {
        self.character.width as f32 * NOTE_HOLD
    }

    /// How far from the side of the screen the pet's centre is once the whole note is in the screen,
    /// and how far it can go.
    fn note_room(&self) -> (f32, f32) {
        (NOTE_WIDTH * self.scale() + self.note_hold(), self.walkway(None).1 - self.area.left)
    }

    /// Where the feet go when the pet sits on the pointer, if there is room for it.
    fn pointer_seat(&self) -> Option<(f32, f32)> {
        let (x, y) = self.pointer?;
        self.room_at(x, y - RIDE_GAP * self.scale())
    }

    /// Where the pet holds a stolen pointer, relative to its feet.
    fn grip(&self, faces_left: bool) -> (f32, f32) {
        let (x, y) = self.character.grip.unwrap_or((0.0, -HUG_HEIGHT * self.scale()));
        (if faces_left { -x } else { x }, y)
    }

    /// The pointer is over this monitor, and no higher above the ground than `reach`.
    fn pointer_is_low(&self, reach: f32) -> bool {
        self.pointer.is_some_and(|(x, y)| {
            let above = (self.area.ground - y) / self.scale();
            (self.area.left..self.area.right).contains(&x) && (-TASKBAR_HEIGHT..=reach).contains(&above)
        })
    }

    /// Where the feet go when the pet takes the pointer.
    fn pointer_hug(&self, faces_left: bool) -> Option<(f32, f32)> {
        let (pointer, (x, y)) = (self.pointer?, self.grip(faces_left));
        self.room_at(pointer.0 - x, pointer.1 - y)
    }

    fn room_at(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let (low, high) = self.walkway(None);
        let fits = (low..=high).contains(&x)
            && (self.area.top + HEADROOM * self.scale()..=self.area.ground).contains(&y);
        fits.then_some((x, y))
    }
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
    paused: bool,
    next_sound: f32,
    last_note: f64,
    /// The side of the screen that the note comes from.
    note_from_left: bool,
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
            paused: false,
            next_sound: 0.0,
            last_note: 0.0,
            note_from_left: false,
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

    /// Height of the feet on the screen, including hops.
    pub fn feet(&self, character: &Character) -> f32 {
        if self.activity != Activity::Hop {
            return self.y;
        }
        let p = (self.elapsed / self.hop_seconds(character)).fract();
        self.y - HOP_HEIGHT * character.display_scale * 4.0 * p * (1.0 - p)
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

    /// Clicks should reach whatever is under a pet that sits on the pointer or is about to.
    pub fn lets_clicks_through(&self) -> bool {
        self.activity == Activity::Ride
            || self.activity == Activity::Fly && self.flight.as_ref().is_some_and(|f| f.chases.is_some())
    }

    /// It gets a note from beyond the side of the screen, so it must not show on the next monitor.
    pub fn is_fetching(&self) -> bool {
        matches!(self.activity, Activity::Fetch | Activity::Drag | Activity::Return)
            || self.activity == Activity::Fly && self.flight.as_ref().is_some_and(|f| f.fetches)
    }

    /// While the pet pulls a note: where the note's near edge is, and whether the note is to the left of it.
    pub fn pulls_note(&self, character: &Character) -> Option<(f32, bool)> {
        let hold = character.width as f32 * NOTE_HOLD;
        let edge = if self.note_from_left { self.x - hold } else { self.x + hold };
        (self.activity == Activity::Drag).then_some((edge, self.note_from_left))
    }

    /// Gives up getting a note. A pet that is outside walks back in.
    pub fn drop_note(&mut self) {
        if matches!(self.activity, Activity::Fetch | Activity::Drag) {
            if self.outside { self.come_back() } else { self.begin(Activity::Idle, 0.4) }
        }
    }

    fn come_back(&mut self) {
        self.outside = true;
        self.faces_left = !self.note_from_left;
        self.begin(Activity::Return, f32::INFINITY);
    }

    /// Partly or fully out of the screen, where it does not react to the mouse.
    fn is_outside(&self) -> bool {
        self.outside && self.is_fetching()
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

    /// While the pet has the pointer, the place where it should be now.
    pub fn carries_pointer_to(&self) -> Option<(f32, f32)> {
        self.carried.filter(|_| self.activity == Activity::Steal)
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
        if self.clingy != Clingy::Off && self.rng.unit() < chance {
            self.events.push(Event::Feather { x: self.x, y: self.y - 45.0 * scale });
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
        self.face_pointer(character.display_scale);
        if self.pokes >= POKES_UNTIL_ANNOYED {
            self.pokes = 0;
            self.perform(Activity::Annoyed, 3.0, character);
        } else {
            self.perform(Activity::Surprised, 1.0, character);
        }
        self.speak(character);
    }

    /// Turns to the pointer, unless it is right above or below.
    fn face_pointer(&mut self, scale: f32) {
        if let Some((x, _)) = self.pointer
            && (x - self.x).abs() > 20.0 * scale
        {
            self.faces_left = x < self.x;
        }
    }

    /// Follows the pointer with its eyes, and notices petting.
    fn notice_pointer(&mut self, dt: f32, world: &World) {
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
    pub fn release(&mut self, display_scale: f32) {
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
        let limit = MAX_THROW_SPEED * display_scale;
        if speed > limit {
            velocity = (velocity.0 * limit / speed, velocity.1 * limit / speed);
        }
        self.fall(velocity);
    }

    fn fall(&mut self, velocity: (f32, f32)) {
        self.perch = None;
        self.velocity = velocity;
        if velocity.0.abs() > 1.0 {
            self.faces_left = velocity.0 < 0.0;
        }
        self.begin(Activity::Fall, f32::INFINITY);
    }

    pub fn update(&mut self, dt: f32, world: &World) {
        self.clock += dt as f64;
        self.elapsed += dt;
        self.notice_pointer(dt, world);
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

    /// Whether the pet should run at the pointer now. Naps and reactions to the user come first.
    fn wants_to_chase(&self, world: &World) -> bool {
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

    fn update_chase(&mut self, dt: f32, world: &World) {
        let s = world.scale();
        self.y = world.area.ground;
        let Some(pointer) = world.pointer else {
            return self.let_go_of_pointer();
        };
        let distance = (pointer.0 - self.x).abs();
        self.closest = self.closest.min(distance);
        let escaped = !self.pointer_low || distance > self.closest + CHASE_ESCAPE * s;
        if escaped || world.pointer_busy || self.elapsed >= LONGEST_CHASE {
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
            self.carried = Some(((self.x + self.hug.0).round(), (self.y + self.hug.1).round()));
        }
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
            self.shed(1.0, world.scale());
            return self.fly_somewhere(world, self.perch.map(|l| l.window));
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
            Clingy::Off => ([0.0; 4], 0.0, f64::INFINITY),
            Clingy::Mild => ([13.0, 3.0, 0.0, 3.0], 0.25, 180.0),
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
        let (needed, room) = world.note_room();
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
                self.shed(loose, world.scale());
                return self.fly_somewhere(world, None);
            }
            Activity::Ride => return self.fly_to_pointer(world, false, 0),
            Activity::Steal => {
                self.last_theft = self.clock;
                return self.fly_to_pointer(world, true, 0);
            }
            Activity::Note => return self.fetch_note(world),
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

    /// Leaves the screen by the nearer side to get a note.
    fn fetch_note(&mut self, world: &World) {
        self.note_from_left = self.x - world.area.left < world.area.right - self.x;
        self.outside = false;
        let out = self.out_of_sight(world);
        if world.character.has("fly") && (out - self.x).abs() > WALK_OUT_DISTANCE * world.scale() {
            self.take_off((out, world.area.ground), None, None, false, world);
            if let Some(flight) = &mut self.flight {
                flight.fetches = true;
            }
        } else {
            self.faces_left = self.note_from_left;
            self.begin(Activity::Fetch, f32::INFINITY);
        }
    }

    /// Just past the side of the screen that the note comes from.
    fn out_of_sight(&self, world: &World) -> f32 {
        let half = world.character.width as f32 / 2.0;
        if self.note_from_left { world.area.left - half } else { world.area.right + half }
    }

    fn begin_drag(&mut self, world: &World) {
        if self.paused || self.clingy == Clingy::Off {
            return self.come_back(); // Changed while it was on its way.
        }
        let (needed, room) = world.note_room();
        self.note_pull = (needed + self.rng.range(20.0, 160.0) * world.scale()).min(room);
        self.last_note = self.clock;
        self.outside = true;
        self.x = self.out_of_sight(world);
        self.faces_left = self.note_from_left; // Towards the note, so it walks backwards.
        self.begin(Activity::Drag, f32::INFINITY);
        let text = self.rng.unit();
        self.events.push(Event::Note { text });
    }

    fn update_fetching(&mut self, dt: f32, world: &World) {
        let c = world.character;
        self.y = world.area.ground;
        let speed = if c.walk_speed > 0.0 { c.walk_speed } else { HOP_LENGTH * world.scale() / self.hop_seconds(c) };
        // From here on, distances are from the side of the screen, and positive inside it.
        let (side, inwards) = if self.note_from_left { (world.area.left, 1.0) } else { (world.area.right, -1.0) };
        let half = c.width as f32 / 2.0;
        let mut inside = (self.x - side) * inwards;
        let arrived = match self.activity {
            Activity::Fetch => {
                inside = (inside - speed * dt).max(-half);
                inside == -half
            }
            Activity::Drag if self.elapsed < PICK_UP => false,
            Activity::Drag => {
                inside = (inside + speed * dt).min(self.note_pull);
                inside == self.note_pull
            }
            _ => {
                inside = (inside + speed * dt).min(half);
                inside == half
            }
        };
        self.x = side + inside * inwards;
        self.outside = inside < half;
        match self.activity {
            _ if !arrived => {}
            Activity::Fetch => self.begin_drag(world),
            Activity::Drag => self.perform(Activity::Note, 3.0, c),
            _ => self.begin(Activity::Idle, 1.0),
        }
    }

    /// Flies to a random window or a spot on the ground, but not to the window `avoid`.
    fn fly_somewhere(&mut self, world: &World, avoid: Option<isize>) {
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
        let soars = world.is_upright() && self.is_standing();
        let (low, high) = world.walkway(perch);
        let mut x = self.rng.range(low, high);
        for _ in 0..4 {
            // Prefer a real journey over landing almost where it started.
            if (x - self.x).abs() > 150.0 * world.scale() {
                break;
            }
            x = self.rng.range(low, high);
        }
        self.take_off((x, perch.map_or(world.area.ground, |l| l.y)), perch, None, false, world);
        if soars {
            self.soar(world);
        }
    }

    /// Makes the flight that just began a wide loop, high up the screen.
    fn soar(&mut self, world: &World) {
        let part = self.rng.range(SOAR.0, SOAR.1);
        let (low, high) = world.walkway(None);
        let Some(flight) = &mut self.flight else {
            return;
        };
        let (from, to) = (flight.from, flight.to);
        let room = from.1.min(to.1) - (world.area.top + HEADROOM * world.scale());
        flight.arc = flight.arc.max(room * part);
        // It swings the furthest after a quarter and three quarters of the way.
        let (first, last) = (from.0 + (to.0 - from.0) * 0.25, from.0 + (to.0 - from.0) * 0.75);
        let (right, left) = ((high - first).min(last - low), (first - low).min(high - last));
        flight.sway = if right > left { right.max(0.0) } else { -left.max(0.0) };
        let points: Vec<_> = (0..=32).map(|i| flight.at(i as f32 / 32.0)).collect();
        let length: f32 = points.windows(2).map(|p| (p[1].0 - p[0].0).hypot(p[1].1 - p[0].1)).sum();
        self.duration = self.duration.max(length / (FLY_SPEED * world.scale()));
    }

    /// Flies to the pointer to take it or to sit on it. `chases` is how often it has moved away so far.
    fn fly_to_pointer(&mut self, world: &World, steals: bool, chases: u32) {
        let left = world.pointer.is_some_and(|(x, _)| x < self.x);
        let target = if steals { world.pointer_hug(left) } else { world.pointer_seat() };
        match target {
            Some(to) if chases <= MAX_CHASES => {
                self.take_off(to, None, Some(chases), steals, world);
                if steals {
                    self.faces_left = left; // Beak first, even when it starts right beside the pointer.
                }
            }
            _ => self.fly_somewhere(world, None),
        }
    }

    fn take_off(
        &mut self,
        to: (f32, f32),
        perch: Option<Ledge>,
        chases: Option<u32>,
        steals: bool,
        world: &World,
    ) {
        let distance = (to.0 - self.x).hypot(to.1 - self.y);
        if (to.0 - self.x).abs() > 1.0 {
            self.faces_left = to.0 < self.x;
        }
        self.perch = None;
        self.flight = Some(Flight {
            from: (self.x, self.y),
            to,
            perch,
            chases,
            steals,
            fetches: false,
            arc: (distance * 0.25).min(90.0 * world.scale()),
            sway: 0.0,
        });
        self.begin(Activity::Fly, (distance / (FLY_SPEED * world.scale())).max(0.45));
    }

    fn begin_theft(&mut self, pointer: (f32, f32), world: &World) {
        self.last_catch = self.clock;
        self.hug = (pointer.0 - self.x, pointer.1 - self.y);
        self.carried = Some(pointer);
        self.struggle = 0.0;
        self.legs = 0;
        self.steal_leg(world);
    }

    /// Chooses the next place to run to with the pointer.
    fn steal_leg(&mut self, world: &World) {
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
            self.carried = Some(((self.x + self.hug.0).round(), (self.y + self.hug.1).round()));
        }
        self.flight =
            Some(Flight { from: (self.x, self.y), to: (x, y), perch: None, chases: None, steals: true, fetches: false, arc: 0.0, sway: 0.0 });
        self.legs += 1;
        // `begin` would restart the sound.
        self.activity = Activity::Steal;
        self.duration = STEAL_LEG;
        self.elapsed = 0.0;
        self.next_sound = if self.legs == 1 { 0.0 } else { f32::INFINITY };
    }

    fn update_theft(&mut self, dt: f32, world: &World) {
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
        let eased = p * p * (3.0 - 2.0 * p);
        self.x = from.0 + (to.0 - from.0) * eased;
        self.y = from.1 + (to.1 - from.1) * eased;
        let settle = 1.0 - (-14.0 * dt).exp();
        let grip = world.grip(self.faces_left);
        self.hug.0 += (grip.0 - self.hug.0) * settle;
        self.hug.1 += (grip.1 - self.hug.1) * settle;
        self.carried = Some(((self.x + self.hug.0).round(), (self.y + self.hug.1).round()));
        if p >= 1.0 {
            if self.legs < STEAL_LEGS {
                return self.steal_leg(world);
            }
            self.last_theft = self.clock;
            self.carried = None;
            self.fly_somewhere(world, None);
        }
    }

    fn update_ride(&mut self, dt: f32, world: &World) {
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

    /// Call this when the ground is suddenly higher or lower, as when a keyboard opens on a phone.
    /// The pet flies up or drops down to it, instead of being there at once.
    pub fn ground_moved(&mut self, world: &World) {
        let ground = world.area.ground;
        if self.perch.is_some() || self.activity == Activity::Held {
            return;
        }
        let goal = match &self.flight {
            Some(flight) if flight.perch.is_none() && flight.chases.is_none() => Some(flight.to.0),
            Some(_) => return,
            None => (self.y > ground).then_some(self.x),
        };
        if let Some(x) = goal {
            self.take_off((x, ground), None, None, false, world);
        } else if self.is_standing() && self.y < ground {
            self.fall((0.0, 0.0));
        }
    }

    fn update_flight(&mut self, world: &World) {
        let Some(flight) = &self.flight else {
            return self.fall((0.0, 0.0));
        };
        let (from, to, perch, chases, steals) = (flight.from, flight.to, flight.perch, flight.chases, flight.steals);
        let p = (self.elapsed / self.duration).min(1.0);
        let eased = p * p * (3.0 - 2.0 * p);
        let (mut x, y) = flight.at(eased);
        if flight.sway != 0.0 {
            // Its loop may go a little past the side, and it turns around on the way.
            let (low, high) = world.walkway(None);
            x = x.clamp(low, high);
            if (x - self.x).abs() > 0.1 {
                self.faces_left = x < self.x;
            }
        }
        (self.x, self.y) = (x, y);
        // Do not leave through the top, unless the pet was dropped up there.
        let ceiling = (world.area.top + HEADROOM * world.scale()).min(from.1);
        self.y = self.y.max(ceiling);

        if p >= 1.0 && self.is_fetching() {
            self.flight = None;
            return self.begin_drag(world);
        }
        if let Some(chases) = chases {
            // Look again near the end, when the pointer's new place matters.
            if p >= 0.6 {
                let target = if steals { world.pointer_hug(self.faces_left) } else { world.pointer_seat() };
                let near = target.is_some_and(|s| (s.0 - to.0).hypot(s.1 - to.1) <= CHASE_DISTANCE * world.scale());
                if !near {
                    return self.fly_to_pointer(world, steals, chases + 1);
                }
            }
            if p >= 1.0 {
                self.flight = None;
                if steals {
                    return match world.pointer {
                        Some(pointer) if !world.pointer_busy => self.begin_theft(pointer, world),
                        _ => self.fly_somewhere(world, None),
                    };
                }
                let seconds = self.rng.range(4.0, 8.0);
                return self.begin(Activity::Ride, seconds);
            }
        }
        if let Some(target) = perch
            && (self.ledge_check_due() || p >= 1.0)
        {
            let there = world
                .usable_ledges()
                .into_iter()
                .find(|l| l.window == target.window && !has_moved(l, &target) && l.left <= to.0 && to.0 <= l.right);
            if there.is_none() {
                return self.fly_somewhere(world, Some(target.window));
            }
        }
        if p >= 1.0 {
            self.land(perch, world);
        }
    }

    fn update_fall(&mut self, dt: f32, world: &World) {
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

    fn land(&mut self, perch: Option<Ledge>, world: &World) {
        self.flight = None;
        self.perch = perch;
        self.y = perch.map_or(world.area.ground, |l| l.y);
        let pause = self.rng.range(1.0, 4.0);
        self.begin(Activity::Idle, pause);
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

fn has_moved(now: &Ledge, before: &Ledge) -> bool {
    (now.origin - before.origin).abs() > STARTLE_DISTANCE || (now.y - before.y).abs() > STARTLE_DISTANCE
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::character::Source;
    use std::path::Path;

    const AREA: Area = Area { left: 0.0, right: 1000.0, top: 0.0, ground: 700.0 };
    const SHELF: Ledge = Ledge { window: 7, origin: 200.0, left: 200.0, right: 800.0, y: 300.0 };
    const STEP: f32 = 1.0 / 60.0;

    fn green_lovebird() -> Character {
        Character::load(&Source::Folder(Path::new(env!("CARGO_MANIFEST_DIR")).join("../characters/green-lovebird")), 1.0).unwrap()
    }

    /// A pointer on another monitor, where the pet ignores it.
    const FAR_AWAY: (f32, f32) = (-5000.0, -5000.0);

    fn step(pet: &mut Pet, c: &Character, dt: f32, ledges: &[Ledge]) {
        step_near(pet, c, dt, ledges, FAR_AWAY);
    }

    fn step_near(pet: &mut Pet, c: &Character, dt: f32, ledges: &[Ledge], pointer: (f32, f32)) {
        pet.update(dt, &World { area: AREA, character: c, pointer: Some(pointer), pointer_busy: false, ledges: &|| ledges.to_vec() });
    }

    /// Standing on the ground at x = 500, for a long time.
    fn standing(activity: Activity, c: &Character) -> Pet {
        let mut pet = Pet::new(&AREA, c, Rng::new(31));
        pet.x = 500.0;
        pet.begin(activity, 1000.0);
        pet
    }


    /// Moves around for a second, then rests for four.
    fn wandering_pointer(i: usize) -> (f32, f32) {
        let t = (i / 300) as f32 + ((i % 300) as f32 / 60.0).min(1.0);
        (500.0 + 380.0 * (t * 1.3).sin(), 400.0 + 250.0 * (t * 0.7).cos())
    }

    fn perched(seed: u64) -> Pet {
        let c = green_lovebird();
        let mut pet = Pet::new(&AREA, &c, Rng::new(seed));
        (pet.x, pet.y, pet.perch) = (500.0, SHELF.y, Some(SHELF));
        pet.begin(Activity::Sleep, 1000.0);
        pet
    }

    fn settle(pet: &mut Pet, c: &Character, ledges: &[Ledge]) {
        for _ in 0..1200 {
            step(pet, c, STEP, ledges);
            if pet.activity == Activity::Idle {
                return;
            }
        }
        panic!("still {:?} after 20 seconds", pet.activity);
    }

    #[test]
    fn hours_of_life_stay_on_screen_and_use_every_activity() {
        let c = green_lovebird();
        for seed in 1..6 {
            let mut pet = Pet::new(&AREA, &c, Rng::new(seed * 7919));
            let mut seconds = [0.0f32; Activity::Ride as usize + 1];
            let mut on_window = 0.0;
            for i in 0..216_000 {
                step_near(&mut pet, &c, STEP, &[SHELF], wandering_pointer(i));
                let past_the_side = if pet.is_fetching() { 128.0 } else { 0.0 };
                assert!((64.0 - past_the_side..=936.0 + past_the_side).contains(&pet.x), "x is {}", pet.x);
                assert!((HEADROOM..=700.0).contains(&pet.y), "y is {}", pet.y);
                seconds[pet.activity as usize] += STEP;
                if pet.perch.is_some() {
                    assert_eq!(pet.y, SHELF.y);
                    on_window += STEP;
                }
            }
            for a in [
                Activity::Idle, Activity::Walk, Activity::Follow, Activity::Hop, Activity::Sleep, Activity::Fly,
                Activity::Preen, Activity::Sing, Activity::Play, Activity::Ride,
            ] {
                assert!(seconds[a as usize] > 5.0, "seed {seed}: {a:?} for {} s", seconds[a as usize]);
            }
            assert!((300.0..3300.0).contains(&on_window), "seed {seed}: {on_window} s on the window");
        }
    }

    #[test]
    fn flights_and_hops_move_smoothly() {
        let c = green_lovebird();
        let mut pet = Pet::new(&AREA, &c, Rng::new(77));
        let mut last = (pet.x, pet.feet(&c));
        for i in 0..216_000 {
            step_near(&mut pet, &c, STEP, &[SHELF], wandering_pointer(i));
            let now = (pet.x, pet.feet(&c));
            let jump = (now.0 - last.0).hypot(now.1 - last.1);
            assert!(jump < 25.0, "jumped {jump} px while {:?}", pet.activity);
            last = now;
        }
    }

    #[test]
    fn flies_often_and_uses_the_height_of_an_upright_screen() {
        let c = green_lovebird();
        let phone = Area { left: 0.0, right: 360.0, top: 24.0, ground: 700.0 };
        // Flights in an hour, the part of the time in the air, and how high it gets.
        let live = |area: Area, ledges: &[Ledge]| {
            let mut pet = Pet::new(&area, &c, Rng::new(2024));
            pet.clingy = Clingy::Off; // As on a phone. Notes would take it off the screen.
            let (mut flights, mut airborne, mut highest, mut last) = (0, 0.0, area.ground, (pet.x, pet.y));
            for _ in 0..216_000 {
                let flew = pet.activity == Activity::Fly;
                pet.update(STEP, &World { area, character: &c, pointer: None, pointer_busy: false, ledges: &|| ledges.to_vec() });
                let flies = pet.activity == Activity::Fly;
                flights += (flies && !flew) as u32;
                airborne += if flies { STEP } else { 0.0 };
                highest = highest.min(pet.y);
                let half = c.width as f32 / 2.0;
                assert!((area.left + half - 0.01..=area.right - half + 0.01).contains(&pet.x), "x is {}", pet.x);
                assert!(pet.y >= area.top + HEADROOM - 0.01, "y is {}", pet.y);
                let jump = (pet.x - last.0).hypot(pet.y - last.1);
                assert!(jump < 25.0, "jumped {jump} px while {:?}", pet.activity);
                last = (pet.x, pet.y);
            }
            println!("{flights} flights, {:.1}% of the time", airborne / 36.0);
            (flights, airborne / 3600.0, area.ground - highest)
        };
        let (flights, airborne, height) = live(phone, &[]);
        assert!(flights > 120 && airborne < 0.25 && height > 450.0, "{flights}, {airborne}, {height}");
        let (flights, airborne, _) = live(AREA, &[SHELF]);
        assert!(flights > 90 && airborne < 0.12, "{flights}, {airborne}");
        assert!(live(AREA, &[]).2 <= 90.0, "a wide screen without windows keeps its low flights");
    }

    #[test]
    fn turns_around_at_the_edge() {
        let c = green_lovebird();
        let mut pet = Pet::new(&AREA, &c, Rng::new(3));
        (pet.x, pet.faces_left) = (935.9, false);
        pet.begin(Activity::Walk, 100.0);
        step(&mut pet, &c, 0.1, &[]);
        assert!(pet.faces_left);
        step(&mut pet, &c, 0.1, &[]);
        assert!(pet.x < 936.0);
    }

    #[test]
    fn falls_when_its_window_closes_then_recovers() {
        let c = green_lovebird();
        let mut pet = perched(11);
        step(&mut pet, &c, STEP, &[SHELF]);
        assert_eq!(pet.activity, Activity::Sleep);
        for _ in 0..12 {
            step(&mut pet, &c, STEP, &[]);
        }
        assert_eq!(pet.activity, Activity::Fall);
        settle(&mut pet, &c, &[]);
        assert_eq!((pet.y, pet.perch), (700.0, None));
    }

    #[test]
    fn flies_off_when_its_window_moves() {
        let c = green_lovebird();
        for (dx, dy) in [(40.0, 0.0), (0.0, 40.0)] {
            let mut pet = perched(12);
            let moved =
                Ledge { origin: 200.0 + dx, left: 200.0 + dx, right: 800.0 + dx, y: 300.0 + dy, ..SHELF };
            step(&mut pet, &c, STEP, &[moved]);
            assert_eq!(pet.activity, Activity::Fly);
            settle(&mut pet, &c, &[moved]);
        }
    }

    #[test]
    fn flies_off_when_its_window_moves_to_the_top_of_the_screen() {
        let c = green_lovebird();
        let mut pet = perched(12);
        step(&mut pet, &c, STEP, &[Ledge { y: 0.0, ..SHELF }]);
        assert_eq!(pet.activity, Activity::Fly);
    }

    #[test]
    fn leaves_when_another_window_covers_its_spot() {
        let c = green_lovebird();
        let mut pet = perched(13);
        step(&mut pet, &c, STEP, &[Ledge { right: 450.0, ..SHELF }]);
        assert_eq!(pet.activity, Activity::Fall);
    }

    #[test]
    fn changes_course_when_the_target_window_disappears() {
        let c = green_lovebird();
        for seed in 1..200 {
            let mut pet = Pet::new(&AREA, &c, Rng::new(seed));
            pet.fly_somewhere(&World { area: AREA, character: &c, ledges: &|| vec![SHELF], pointer: Some(FAR_AWAY), pointer_busy: false }, None);
            settle(&mut pet, &c, &[]);
            assert_eq!((pet.y, pet.perch), (700.0, None));
        }
    }

    #[test]
    fn dropped_gently_above_a_window_it_lands_there() {
        let c = green_lovebird();
        let mut pet = Pet::new(&AREA, &c, Rng::new(21));
        pet.grab();
        for _ in 0..20 {
            step(&mut pet, &c, STEP, &[SHELF]);
            pet.drag_to(500.0, 260.0);
        }
        assert_eq!((pet.x, pet.y), (500.0, 260.0));
        pet.release(1.0);
        settle(&mut pet, &c, &[SHELF]);
        assert_eq!((pet.x, pet.perch), (500.0, Some(SHELF)));
    }

    #[test]
    fn thrown_hard_it_follows_the_throw_and_ends_up_standing() {
        let c = green_lovebird();
        for (vx, vy) in [(60.0, -20.0), (-60.0, -20.0), (0.0, -60.0), (5.0, 60.0)] {
            let mut pet = Pet::new(&AREA, &c, Rng::new(22));
            pet.grab();
            for i in 0..5 {
                step(&mut pet, &c, STEP, &[]);
                pet.drag_to(500.0 + vx * i as f32, 400.0 + vy * i as f32);
            }
            pet.release(1.0);
            assert!(pet.velocity.0.hypot(pet.velocity.1) <= MAX_THROW_SPEED + 1.0);
            assert!(pet.velocity.0 * vx >= 0.0 && pet.velocity.1 * vy > 0.0);
            settle(&mut pet, &c, &[]);
            assert_eq!(pet.y, 700.0);
            assert!((64.0..=936.0).contains(&pet.x));
        }
    }

    #[test]
    fn holding_still_before_letting_go_is_not_a_throw() {
        let c = green_lovebird();
        let mut pet = Pet::new(&AREA, &c, Rng::new(23));
        pet.grab();
        for i in 0..40 {
            step(&mut pet, &c, STEP, &[]);
            pet.drag_to(300.0 + 20.0 * i.min(10) as f32, 400.0);
        }
        pet.release(1.0);
        assert_eq!(pet.velocity, (0.0, 0.0));
    }

    #[test]
    fn survives_a_screen_narrower_than_the_pet() {
        let c = green_lovebird();
        let tiny = Area { left: 0.0, right: 50.0, top: 0.0, ground: 40.0 };
        let mut pet = Pet::new(&tiny, &c, Rng::new(5));
        for _ in 0..10_000 {
            pet.update(0.05, &World { area: tiny, character: &c, ledges: &Vec::new, pointer: Some(FAR_AWAY), pointer_busy: false });
        }
        assert_eq!(pet.x, 64.0);
    }

    #[test]
    fn sleeping_pet_rarely_wakes_the_computer() {
        let c = green_lovebird();
        let mut pet = Pet::new(&AREA, &c, Rng::new(9));
        pet.begin(Activity::Sleep, 30.0);
        assert!(pet.next_update_in(&c) > 0.5);
    }

    /// Rubs the pointer from side to side over the pet at 400 pixels per second.
    fn rub(pet: &mut Pet, c: &Character, seconds: f32) {
        for i in 0..(seconds / STEP) as usize {
            let sweep = (i as f32 * 400.0 * STEP) % 120.0;
            let x = pet.x - 30.0 + if sweep < 60.0 { sweep } else { 120.0 - sweep };
            step_near(pet, c, STEP, &[], (x, 650.0));
        }
    }

    #[test]
    fn petting_makes_it_happy_even_from_sleep_and_lasts_as_long_as_the_petting() {
        let c = green_lovebird();
        for activity in [Activity::Idle, Activity::Sleep, Activity::Preen, Activity::Annoyed] {
            let mut pet = standing(activity, &c);
            rub(&mut pet, &c, 1.0);
            assert_eq!(pet.activity, Activity::Happy, "from {activity:?}");
            rub(&mut pet, &c, 5.0);
            assert_eq!(pet.activity, Activity::Happy);
            for _ in 0..120 {
                step(&mut pet, &c, STEP, &[]);
            }
            assert_ne!(pet.activity, Activity::Happy);
        }
    }

    #[test]
    fn passing_over_the_pet_or_resting_on_it_is_not_petting() {
        let c = green_lovebird();
        for pixels_per_step in [2.0, 8.0, 25.0, 70.0] {
            let mut pet = standing(Activity::Sleep, &c);
            let mut x = 300.0;
            while x < 700.0 {
                step_near(&mut pet, &c, STEP, &[], (x, 650.0));
                x += pixels_per_step;
            }
            for _ in 0..200 {
                step_near(&mut pet, &c, STEP, &[], (500.0, 650.0));
            }
            assert_eq!(pet.activity, Activity::Sleep, "{pixels_per_step} px per step");
        }
    }

    #[test]
    fn one_click_surprises_it_and_three_make_it_leave() {
        let c = green_lovebird();
        let mut pet = standing(Activity::Sleep, &c);
        pet.poke(&c);
        assert_eq!(pet.activity, Activity::Surprised);
        settle(&mut pet, &c, &[]);

        let mut pet = standing(Activity::Idle, &c);
        for expected in [Activity::Surprised, Activity::Surprised, Activity::Annoyed, Activity::Annoyed] {
            pet.poke(&c);
            assert_eq!(pet.activity, expected);
            step(&mut pet, &c, 0.2, &[]);
        }
        while pet.activity == Activity::Annoyed {
            step(&mut pet, &c, STEP, &[]);
        }
        assert_eq!(pet.activity, Activity::Fly);
    }

    #[test]
    fn slow_clicks_never_annoy_it() {
        let c = green_lovebird();
        let mut pet = standing(Activity::Idle, &c);
        for _ in 0..6 {
            pet.begin(Activity::Idle, 1000.0);
            pet.poke(&c);
            assert_eq!(pet.activity, Activity::Surprised);
            pet.begin(Activity::Idle, 1000.0);
            for _ in 0..5 {
                step(&mut pet, &c, 1.0, &[]);
            }
        }
    }

    #[test]
    fn watches_a_nearby_pointer_until_it_stops_moving() {
        let c = green_lovebird();
        let mut pet = standing(Activity::Idle, &c);
        for (x, y, left, up) in [(350.0, 640.0, true, false), (650.0, 640.0, false, false), (420.0, 480.0, true, true)] {
            step_near(&mut pet, &c, STEP, &[], (x, y));
            step_near(&mut pet, &c, STEP, &[], (x + 1.0, y));
            assert_eq!((pet.faces_left, pet.looks_up), (left, up), "pointer at {x},{y}");
        }
        assert_eq!(pet.animation(&c), "look_up");
        for _ in 0..20 {
            step_near(&mut pet, &c, 0.2, &[], (421.0, 480.0));
        }
        assert_eq!(pet.animation(&c), "idle");
    }

    #[test]
    fn follows_the_pointer_and_stops_beside_it() {
        let c = green_lovebird();
        let mut pet = standing(Activity::Follow, &c);
        pet.clingy = Clingy::Off; // Otherwise it might run to grab a pointer that is this low.
        for _ in 0..1200 {
            step_near(&mut pet, &c, STEP, &[], (300.0, 690.0));
            if pet.activity == Activity::Idle {
                break;
            }
        }
        assert_eq!(pet.activity, Activity::Idle);
        assert!((300.0..=346.0).contains(&pet.x), "stopped at {}", pet.x);
    }

    fn riding(c: &Character) -> Pet {
        let mut pet = standing(Activity::Idle, c);
        let world = World { area: AREA, character: c, pointer: Some((700.0, 400.0)), pointer_busy: false, ledges: &Vec::new };
        pet.fly_to_pointer(&world, false, 0);
        while pet.activity == Activity::Fly {
            assert!(pet.lets_clicks_through());
            pet.update(STEP, &world);
        }
        assert_eq!((pet.activity, pet.x, pet.y), (Activity::Ride, 700.0, 394.0));
        assert!(pet.lets_clicks_through());
        pet
    }

    #[test]
    fn rides_a_slow_pointer_and_leaves_on_its_own() {
        let c = green_lovebird();
        let mut pet = riding(&c);
        for i in 0..120 {
            step_near(&mut pet, &c, STEP, &[], (700.0 - 2.0 * i as f32, 400.0));
            assert_eq!(pet.activity, Activity::Ride);
        }
        assert!((pet.x - 462.0).abs() < 10.0, "x is {}", pet.x);
        for _ in 0..480 {
            step_near(&mut pet, &c, STEP, &[], (462.0, 400.0));
        }
        assert_ne!(pet.activity, Activity::Ride);
        assert!(!pet.lets_clicks_through());
    }

    #[test]
    fn a_shaken_or_unreachable_pointer_ends_the_ride() {
        let c = green_lovebird();
        for pointer in [(500.0, 400.0), (700.0, 20.0), FAR_AWAY] {
            let mut pet = riding(&c);
            step_near(&mut pet, &c, STEP, &[], pointer);
            assert!(matches!(pet.activity, Activity::Fall | Activity::Fly), "{:?}", pet.activity);
            assert!(!pet.lets_clicks_through());
        }
    }

    #[test]
    fn gives_up_on_a_pointer_that_keeps_running_away() {
        let c = green_lovebird();
        let mut pet = standing(Activity::Idle, &c);
        let at = |i: usize| (if (i / 12).is_multiple_of(2) { 200.0 } else { 800.0 }, 400.0);
        pet.fly_to_pointer(&World { area: AREA, character: &c, pointer: Some(at(0)), pointer_busy: false, ledges: &Vec::new }, false, 0);
        for i in 0..900 {
            step_near(&mut pet, &c, STEP, &[], at(i));
            if !pet.lets_clicks_through() {
                return;
            }
        }
        panic!("still chasing after 15 seconds");
    }

    #[test]
    fn a_character_with_only_idle_still_reacts_and_survives() {
        let dir = std::env::temp_dir().join(format!("vipet-test-{}", std::process::id()));
        let bird = Path::new(env!("CARGO_MANIFEST_DIR")).join("../characters/green-lovebird/idle/00.png");
        std::fs::create_dir_all(dir.join("idle")).unwrap();
        std::fs::copy(bird, dir.join("idle/00.png")).unwrap();
        let text = "name='a'\nauthor='b'\nlicense='c'\ndisplay_height=128\nbaseline=240\nstride=56\n[animations.idle]\nfps=5\n";
        std::fs::write(dir.join("character.toml"), text).unwrap();
        let c = Character::load(&Source::Folder(dir.clone()), 1.0).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();

        let mut pet = standing(Activity::Idle, &c);
        rub(&mut pet, &c, 1.0);
        assert_eq!(pet.activity, Activity::Happy);
        for i in 0..200_000 {
            if i % 50 == 0 {
                pet.poke(&c);
            }
            step_near(&mut pet, &c, 0.05, &[SHELF], wandering_pointer(i));
            assert!(pet.next_update_in(&c) > 0.0);
        }
    }

    /// Plays the part of the platform: puts the pointer where the pet carries it, plus the user's own movement.
    fn steal_step(pet: &mut Pet, c: &Character, pointer: &mut (f32, f32), pull: (f32, f32), busy: bool) {
        *pointer = (pointer.0 + pull.0, pointer.1 + pull.1);
        let world = World { area: AREA, character: c, pointer: Some(*pointer), pointer_busy: busy, ledges: &Vec::new };
        pet.update(STEP, &world);
        if let Some(to) = pet.carries_pointer_to() {
            *pointer = to;
        }
    }

    /// A pet that has just taken the pointer at 700, 400.
    fn thief(c: &Character) -> (Pet, (f32, f32)) {
        let mut pet = standing(Activity::Idle, c);
        let mut pointer = (700.0, 400.0);
        let world = World { area: AREA, character: c, pointer: Some(pointer), pointer_busy: false, ledges: &Vec::new };
        pet.fly_to_pointer(&world, true, 0);
        while pet.activity == Activity::Fly {
            assert_eq!(pet.carries_pointer_to(), None);
            steal_step(&mut pet, c, &mut pointer, (0.0, 0.0), false);
        }
        assert_eq!(pet.activity, Activity::Steal);
        (pet, pointer)
    }

    #[test]
    fn a_stolen_pointer_stays_in_the_beak_and_comes_back_within_three_seconds() {
        let c = green_lovebird();
        let (mut pet, mut pointer) = thief(&c);
        let (start, mut steps) = (pointer, 0);
        while pet.activity == Activity::Steal {
            let (before, faced_left) = (pointer, pet.faces_left);
            steal_step(&mut pet, &c, &mut pointer, (0.0, 0.0), false);
            // It only jumps when the bird turns around, together with the beak.
            assert!(pet.faces_left != faced_left || (pointer.0 - before.0).hypot(pointer.1 - before.1) < 20.0);
            if pet.activity != Activity::Steal {
                break;
            }
            assert!(!pet.lets_clicks_through());
            assert_eq!(pet.animation(&c), "carry");
            let (x, y) = c.grip.unwrap();
            let x = if pet.faces_left { -x } else { x };
            let off = (pointer.0 - pet.x - x).hypot(pointer.1 - pet.y - y);
            assert!(off < 2.0, "{off} pixels from the beak after {steps} steps");
            steps += 1;
        }
        assert!(steps as f32 * STEP < 3.0);
        assert!((pointer.0 - start.0).hypot(pointer.1 - start.1) > 100.0);
        assert_eq!(pet.carries_pointer_to(), None);
    }

    #[test]
    fn takes_the_pointer_beak_first_from_either_side() {
        let c = green_lovebird();
        for (x, left) in [(300.0, false), (690.0, false), (710.0, true), (1200.0, true)] {
            let mut pet = standing(Activity::Idle, &c);
            pet.x = x;
            let mut pointer = (700.0, 400.0);
            let world = World { area: AREA, character: &c, pointer: Some(pointer), pointer_busy: false, ledges: &Vec::new };
            pet.fly_to_pointer(&world, true, 0);
            while pet.activity == Activity::Fly {
                assert_eq!(pet.faces_left, left, "from {x}");
                steal_step(&mut pet, &c, &mut pointer, (0.0, 0.0), false);
            }
            assert_eq!((pet.activity, pet.faces_left), (Activity::Steal, left), "from {x}");
        }
    }

    #[test]
    fn shaking_pulling_or_clicking_frees_a_stolen_pointer_quickly() {
        let c = green_lovebird();
        for (pull, busy) in [((25.0, 0.0), false), ((-8.0, 0.0), false), ((0.0, 4.0), false), ((0.0, 0.0), true)] {
            let (mut pet, mut pointer) = thief(&c);
            for i in 0..45 {
                let way = if pull.0 == 25.0 && i % 2 == 1 { -1.0 } else { 1.0 };
                steal_step(&mut pet, &c, &mut pointer, (pull.0 * way, pull.1), busy);
            }
            assert_ne!(pet.activity, Activity::Steal, "{pull:?}, button {busy}");
            assert_eq!(pet.carries_pointer_to(), None);
        }
    }

    /// Moves the pointer to `at` until the pet runs at it. Some pets are not tempted, so it tries several.
    fn chasing(c: &Character, at: (f32, f32)) -> Pet {
        for seed in 1..50 {
            let mut pet = standing(Activity::Idle, c);
            pet.rng = Rng::new(seed * 7919);
            step_near(&mut pet, c, STEP, &[], (at.0, 300.0));
            step_near(&mut pet, c, STEP, &[], at);
            if pet.activity == Activity::Chase {
                return pet;
            }
        }
        panic!("no pet runs to {at:?}");
    }

    #[test]
    fn usually_runs_at_a_pointer_that_comes_to_the_taskbar() {
        let c = green_lovebird();
        let runs = |clingy: Clingy, activity: Activity, at: (f32, f32), busy: bool| {
            let mut runs = 0;
            for seed in 1..=1000u64 {
                let mut pet = standing(activity, &c);
                // The first number from a small seed is always small.
                pet.rng = Rng::new(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
                pet.clingy = clingy;
                for pointer in [(at.0, 300.0), at, (at.0 + 1.0, at.1)] {
                    pet.update(STEP, &World { area: AREA, character: &c, pointer: Some(pointer), pointer_busy: busy, ledges: &Vec::new });
                }
                runs += (pet.activity == Activity::Chase) as u32;
            }
            runs
        };
        for clingy in [Clingy::Mild, Clingy::Needy] {
            for at in [(200.0, 720.0), (800.0, 690.0)] {
                let n = runs(clingy, Activity::Idle, at, false);
                assert!((750..=850).contains(&n), "{n} of 1000");
            }
        }
        assert_eq!(runs(Clingy::Off, Activity::Idle, (200.0, 720.0), false), 0);
        assert_eq!(runs(Clingy::Needy, Activity::Sleep, (200.0, 720.0), false), 0, "asleep");
        assert_eq!(runs(Clingy::Needy, Activity::Idle, (200.0, 720.0), true), 0, "mouse in use");
        assert_eq!(runs(Clingy::Needy, Activity::Idle, (200.0, 500.0), false), 0, "too high");
        assert_eq!(runs(Clingy::Needy, Activity::Idle, (540.0, 690.0), false), 0, "about to be petted");
    }

    #[test]
    fn a_pointer_caught_at_the_taskbar_is_carried_off() {
        let c = green_lovebird();
        for at in [(0.0, 740.0), (150.0, 720.0), (390.0, 660.0), (700.0, 720.0), (999.0, 755.0)] {
            let mut pet = chasing(&c, at);
            let mut pointer = at;
            while pet.activity == Activity::Chase {
                assert_eq!((pet.animation(&c), pet.faces_left), ("chase", at.0 < 500.0));
                assert_eq!((pet.carries_pointer_to(), pointer), (None, at), "it only runs");
                let before = pet.x;
                steal_step(&mut pet, &c, &mut pointer, (0.0, 0.0), false);
                assert!((pet.x - before).abs() < 5.0 && pet.clock < 5.0);
            }
            assert_eq!((pet.activity, pet.animation(&c)), (Activity::Steal, "carry"), "at {at:?}");
            while pet.activity == Activity::Steal {
                // Inside the pet's own window, so that a click cannot hit the taskbar.
                assert!((pointer.0 - pet.x).abs() <= 64.0 && (-120.0..8.0).contains(&(pointer.1 - pet.y)), "{pointer:?}");
                steal_step(&mut pet, &c, &mut pointer, (0.0, 0.0), false);
            }
            assert!((pointer.0 - at.0).hypot(pointer.1 - at.1) > 100.0);
            // The next visit comes too soon.
            settle(&mut pet, &c, &[]);
            let x = if pet.x < 500.0 { 900.0 } else { 100.0 };
            for y in [300.0, 720.0] {
                step_near(&mut pet, &c, STEP, &[], (x, y));
            }
            assert!(!pet.tempted);
        }
    }

    #[test]
    fn stops_running_when_the_pointer_gets_away_or_is_used() {
        let c = green_lovebird();
        // Up from the taskbar, along it away from the pet, to another monitor, and a click.
        for (dx, dy, busy) in [(0.0, -10.0, false), (10.0, 0.0, false), (5000.0, 0.0, false), (0.0, 0.0, true)] {
            let mut pet = chasing(&c, (750.0, 720.0));
            let mut pointer = (750.0, 720.0);
            for _ in 0..25 {
                steal_step(&mut pet, &c, &mut pointer, (dx, dy), busy);
                assert_eq!(pet.carries_pointer_to(), None);
            }
            assert_eq!(pet.activity, Activity::Idle, "{dx}, {dy}, button {busy}");
            assert!(!pet.tempted, "it tries once for each visit");
        }
        for stop in [Pet::let_go_of_pointer, |p: &mut Pet| p.set_paused(true)] {
            let mut pet = chasing(&c, (750.0, 720.0));
            stop(&mut pet);
            assert_eq!(pet.activity, Activity::Idle);
        }
    }

    /// Two hours with a pointer that often moves and rests.
    fn live_with(clingy: Clingy) -> ([f32; Activity::Ride as usize + 1], Vec<Event>) {
        let c = green_lovebird();
        let mut pet = Pet::new(&AREA, &c, Rng::new(404));
        pet.clingy = clingy;
        let mut seconds = [0.0; Activity::Ride as usize + 1];
        for i in 0..432_000 {
            let pointer = pet.carries_pointer_to().unwrap_or(wandering_pointer(i));
            step_near(&mut pet, &c, STEP, &[SHELF], pointer);
            seconds[pet.activity as usize] += STEP;
        }
        (seconds, pet.take_events())
    }

    #[test]
    fn clingy_levels_do_what_they_promise() {
        let count = |events: &[Event]| {
            let sum = |test: fn(&Event) -> bool| events.iter().filter(|e| test(e)).count();
            [
                sum(|e| matches!(e, Event::Feather { .. })),
                sum(|e| matches!(e, Event::Note { .. })),
            ]
        };
        let (off, off_events) = live_with(Clingy::Off);
        let (mild, mild_events) = live_with(Clingy::Mild);
        let (needy, needy_events) = live_with(Clingy::Needy);
        for a in [Activity::Follow, Activity::Ride, Activity::Steal, Activity::Fetch, Activity::Drag, Activity::Note] {
            assert_eq!(off[a as usize], 0.0, "{a:?}");
        }
        assert_eq!(count(&off_events), [0, 0]);
        assert_eq!(mild[Activity::Steal as usize], 0.0);
        assert!(needy[Activity::Steal as usize] > 5.0, "stole for {} s", needy[Activity::Steal as usize]);
        let (mild, needy) = (count(&mild_events), count(&needy_events));
        assert!(mild.iter().all(|&n| n > 0) && mild.iter().zip(&needy).all(|(m, n)| m < n), "{mild:?} {needy:?}");
        assert!(mild[1] <= 40 && needy[1] <= 120, "too many notes: {mild:?} {needy:?}");
    }

    fn fetching(c: &Character, x: f32) -> Pet {
        let mut pet = standing(Activity::Idle, c);
        pet.x = x;
        pet.fetch_note(&World { area: AREA, character: c, pointer: Some(FAR_AWAY), pointer_busy: false, ledges: &Vec::new });
        pet
    }

    #[test]
    fn pulls_a_note_in_from_the_nearer_side() {
        let c = green_lovebird();
        for (x, from_left) in [(100.0, true), (450.0, true), (550.0, false), (900.0, false)] {
            let mut pet = fetching(&c, x);
            while pet.pulls_note(&c).is_none() {
                assert!(pet.is_fetching() && pet.clock < 10.0, "from {x}");
                step(&mut pet, &c, STEP, &[]);
            }
            assert!(pet.take_events().iter().any(|e| matches!(e, Event::Note { .. })));
            assert_eq!(pet.x, if from_left { -64.0 } else { 1064.0 });
            let mut note = pet.pulls_note(&c).unwrap();
            assert!(if from_left { note.0 <= 0.0 } else { note.0 >= 1000.0 }, "the note starts out of sight");
            while let Some(now) = pet.pulls_note(&c) {
                assert_eq!((now.1, pet.faces_left), (from_left, from_left), "it holds the note in its beak");
                assert!((now.0 - note.0).abs() < 2.0, "the note jumped");
                note = now;
                step(&mut pet, &c, STEP, &[]);
            }
            assert_eq!(pet.activity, Activity::Note);
            assert!(pet.clock < 20.0, "it took {} s", pet.clock);
            let far_edge = if from_left { note.0 - NOTE_WIDTH } else { note.0 + NOTE_WIDTH };
            assert!((0.0..=1000.0).contains(&far_edge), "the note ends at {far_edge}");
        }
    }

    #[test]
    fn a_pet_disturbed_while_it_gets_a_note_comes_back_without_jumping() {
        let c = green_lovebird();
        for start in [100.0, 450.0, 900.0] {
            for wait in (0..900).step_by(20) {
                let ways: [fn(&mut Pet, &Character); 3] = [|p, _| p.set_paused(true), |p, _| p.drop_note(), Pet::poke];
                for disturb in ways {
                    let mut pet = fetching(&c, start);
                    for _ in 0..wait {
                        step(&mut pet, &c, STEP, &[]);
                    }
                    disturb(&mut pet, &c);
                    let mut last = pet.x;
                    for _ in 0..1800 {
                        step(&mut pet, &c, STEP, &[]);
                        assert!((pet.x - last).abs() < 25.0, "jumped from {last} to {}", pet.x);
                        last = pet.x;
                        if !pet.is_fetching() {
                            assert!((64.0..=936.0).contains(&pet.x), "{:?} at {}", pet.activity, pet.x);
                        }
                    }
                    if pet.is_paused() {
                        assert_eq!(pet.activity, Activity::Sleep, "from {start} after {wait} steps");
                    }
                }
            }
        }
    }

    #[test]
    fn it_sings_one_phrase_per_second_and_is_silent_when_asleep() {
        let c = green_lovebird();
        let mut pet = standing(Activity::Idle, &c);
        pet.perform(Activity::Sing, 4.0, &c);
        while pet.activity == Activity::Sing {
            step(&mut pet, &c, STEP, &[]);
        }
        let songs = pet.take_events().into_iter().filter(|e| matches!(e, Event::Sound("sing", _))).count();
        assert_eq!(songs, 4);
        let mut pet = standing(Activity::Sleep, &c);
        for _ in 0..1000 {
            step(&mut pet, &c, STEP, &[]);
        }
        assert_eq!(pet.take_events(), []);
    }

    #[test]
    fn a_paused_pet_naps_until_resumed_but_can_still_be_petted() {
        let c = green_lovebird();
        let mut pet = standing(Activity::Walk, &c);
        pet.set_paused(true);
        for _ in 0..60_000 {
            step_near(&mut pet, &c, STEP, &[], (700.0, 400.0));
        }
        assert_eq!((pet.activity, pet.x), (Activity::Sleep, 500.0));
        rub(&mut pet, &c, 1.0);
        assert_eq!(pet.activity, Activity::Happy);
        for _ in 0..900 {
            step(&mut pet, &c, STEP, &[]);
        }
        assert_eq!(pet.activity, Activity::Sleep);
        pet.set_paused(false);
        for _ in 0..60 {
            step(&mut pet, &c, STEP, &[]);
        }
        assert_ne!(pet.activity, Activity::Sleep);
    }

    #[test]
    fn letting_go_of_the_pointer_ends_rides_and_thefts() {
        let c = green_lovebird();
        let mut rider = riding(&c);
        rider.let_go_of_pointer();
        let (mut thief, _) = thief(&c);
        thief.let_go_of_pointer();
        for pet in [rider, thief] {
            assert_eq!((pet.activity, pet.carries_pointer_to()), (Activity::Fall, None));
        }
    }

    #[test]
    fn still_notices_windows_after_a_month_without_a_restart() {
        let c = green_lovebird();
        let mut pet = perched(11);
        pet.clock = 30.0 * 86_400.0;
        pet.next_ledge_check = pet.clock;
        for _ in 0..20 {
            step(&mut pet, &c, STEP, &[SHELF]);
        }
        for _ in 0..15 {
            step(&mut pet, &c, STEP, &[]);
        }
        assert_eq!(pet.activity, Activity::Fall);
    }

    #[test]
    fn without_a_pointer_it_lives_on_and_naps_no_more_than_usual() {
        let c = green_lovebird();
        let live = |pointer: Option<(f32, f32)>| {
            let mut pet = Pet::new(&AREA, &c, Rng::new(8080));
            let mut seconds = [0.0f32; Activity::Ride as usize + 1];
            for _ in 0..216_000 {
                pet.update(STEP, &World { area: AREA, character: &c, pointer, pointer_busy: false, ledges: &Vec::new });
                seconds[pet.activity as usize] += STEP;
            }
            seconds
        };
        let (none, still) = (live(None), live(Some(FAR_AWAY)));
        for a in [Activity::Walk, Activity::Hop, Activity::Fly, Activity::Sleep, Activity::Sing] {
            assert!(none[a as usize] > 5.0, "{a:?}");
        }
        for a in [Activity::Follow, Activity::Chase, Activity::Ride, Activity::Steal] {
            assert_eq!(none[a as usize], 0.0, "{a:?}");
        }
        assert!(none[Activity::Sleep as usize] < still[Activity::Sleep as usize] * 0.7);
    }

    #[test]
    fn a_pointer_that_vanishes_ends_everything_that_needs_it() {
        let c = green_lovebird();
        let gone = World { area: AREA, character: &c, pointer: None, pointer_busy: false, ledges: &Vec::new };
        for mut pet in [riding(&c), thief(&c).0, chasing(&c, (750.0, 720.0)), standing(Activity::Follow, &c)] {
            pet.update(STEP, &gone);
            assert!(matches!(pet.activity, Activity::Fall | Activity::Idle), "{:?}", pet.activity);
            assert_eq!(pet.carries_pointer_to(), None);
        }
    }
}
