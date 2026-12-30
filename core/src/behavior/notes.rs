//! Leaving the screen to get a note, and dragging it in.

use super::flight::Goal;
use super::world::{NOTE_HOLD, NOTE_WIDTH, PANEL_WIDTH};
use super::{Activity, Event, HOP_LENGTH, Pet, World};
use crate::character::Character;
use crate::settings::Clingy;

// Distances are in pixels at 100% display scaling, and are multiplied by the scale of the bird.
/// The pet walks out to get a note when the side of the screen is this close, and flies otherwise.
const WALK_OUT_DISTANCE: f32 = 260.0;
/// Seconds out of sight while it picks up the note.
const PICK_UP: f32 = 0.8;
/// News stays longer than a note. No note comes for this much more time after it, in seconds.
const NEWS_STAYS: f64 = 60.0;
/// How many times faster it pulls news than a note, because news goes further into the screen.
const RUSH: f32 = 3.0;
/// How far from the middle of the screen the middle of a panel ends up, as a part of the screen's width.
const OFF_MIDDLE: (f32, f32) = (0.06, 0.2);

impl Pet {
    /// It gets a note from beyond the side of the screen, so it must not show on the next monitor.
    pub fn is_fetching(&self) -> bool {
        matches!(self.activity, Activity::Fetch | Activity::Drag | Activity::Return)
            || self.activity == Activity::Fly && self.flight.as_ref().is_some_and(|f| matches!(f.goal, Goal::Note))
    }

    /// While the pet pulls a note: where the note's near edge is, and whether the note is to the left of it.
    pub fn pulls_note(&self, character: &Character) -> Option<(f32, bool)> {
        let hold = character.width as f32 * NOTE_HOLD;
        let edge = if self.note_from_left { self.x - hold } else { self.x + hold };
        (self.activity == Activity::Drag).then_some((edge, self.note_from_left))
    }

    /// How many times faster than usual the pet walks now.
    pub(super) fn haste(&self) -> f32 {
        if self.activity == Activity::Drag && self.brings_news { RUSH } else { 1.0 }
    }

    /// The pet gets news, or pulls it.
    pub fn is_bringing_news(&self) -> bool {
        self.brings_news && self.is_fetching() && self.activity != Activity::Return
    }

    /// It is free to leave at once. What it does in the air, on its way or with the user comes first.
    pub(super) fn can_get_news(&self, world: &World) -> bool {
        let (needed, room) = world.note_room(PANEL_WIDTH);
        let is_free = matches!(
            self.activity,
            Activity::Idle | Activity::Walk | Activity::Follow | Activity::Sleep | Activity::Preen | Activity::Sing | Activity::Play
        );
        self.has_news && !self.paused && is_free && needed <= room
    }

    /// Gives up getting a note. A pet that is outside walks back in.
    pub fn drop_note(&mut self) {
        if matches!(self.activity, Activity::Fetch | Activity::Drag) {
            if self.outside { self.come_back() } else { self.begin(Activity::Idle, 0.4) }
        }
    }

    pub(super) fn come_back(&mut self) {
        self.outside = true;
        self.faces_left = !self.note_from_left;
        self.begin(Activity::Return, f32::INFINITY);
    }

    /// Partly or fully out of the screen, where it does not react to the mouse.
    pub(super) fn is_outside(&self) -> bool {
        self.outside && self.is_fetching()
    }

    /// Leaves the screen by the nearer side to get a note, or news.
    pub(super) fn fetch_note(&mut self, news: bool, world: &World) {
        self.brings_news = news;
        self.note_from_left = self.x - world.area.left < world.area.right - self.x;
        self.outside = false;
        let out = self.out_of_sight(world);
        let is_far = self.perch.is_some() || (out - self.x).abs() > WALK_OUT_DISTANCE * world.scale();
        if self.perch.is_some() && !world.character.has("fly") {
            self.y += 1.0; // Past the edge that it stands on. It goes on from where it lands.
            return self.fall((0.0, 0.0));
        }
        if world.character.has("fly") && is_far {
            self.take_off((out, world.area.ground), Goal::Note, world);
        } else {
            self.faces_left = self.note_from_left;
            self.begin(Activity::Fetch, f32::INFINITY);
        }
    }

    /// Just past the side of the screen that the note comes from.
    pub(super) fn out_of_sight(&self, world: &World) -> f32 {
        let half = world.character.width as f32 / 2.0;
        if self.note_from_left { world.area.left - half } else { world.area.right + half }
    }

    pub(super) fn begin_drag(&mut self, world: &World) {
        let unwanted = if self.brings_news { !self.has_news } else { self.clingy == Clingy::Off };
        if self.paused || unwanted {
            return self.come_back(); // Changed while it was on its way.
        }
        let (needed, room) = world.note_room(if self.brings_news { PANEL_WIDTH } else { NOTE_WIDTH });
        let further = if self.brings_news {
            // Near the middle of the screen, where the user sees it, but on either side of it.
            let width = world.area.right - world.area.left;
            let side = if self.rng.unit() < 0.5 { -1.0 } else { 1.0 };
            let middle = width * (0.5 + side * self.rng.range(OFF_MIDDLE.0, OFF_MIDDLE.1));
            (middle - PANEL_WIDTH * world.character.display_scale / 2.0).max(0.0)
        } else {
            self.rng.range(20.0, 160.0) * world.scale()
        };
        self.note_pull = (needed + further).min(room);
        self.last_note = self.clock + if self.brings_news { NEWS_STAYS } else { 0.0 };
        self.outside = true;
        self.x = self.out_of_sight(world);
        self.faces_left = self.note_from_left; // Towards the note, so it walks backwards.
        self.begin(Activity::Drag, f32::INFINITY);
        let event = if self.brings_news { Event::News } else { Event::Note { text: self.rng.unit() } };
        self.events.push(event);
    }

    pub(super) fn update_fetching(&mut self, dt: f32, world: &World) {
        let c = world.character;
        self.y = world.area.ground;
        let speed = if c.walk_speed > 0.0 { c.walk_speed } else { HOP_LENGTH * world.scale() / self.hop_seconds(c) };
        let speed = speed * self.haste();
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
}
