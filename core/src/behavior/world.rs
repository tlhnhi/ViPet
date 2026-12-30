//! What the pet can see around it, and where it has room.

use crate::character::Character;
use crate::scenery::{Area, Ledge};

// Distances are in pixels at 100% display scaling, and are multiplied by the scale of the bird,
// except for what belongs to the screen.
/// Space needed above a ledge, so that the pet's head stays on the screen.
pub(super) const HEADROOM: f32 = 90.0;
/// Closest the pet's centre gets to the end of a ledge.
const LEDGE_MARGIN: f32 = 24.0;
const MIN_LEDGE_WIDTH: f32 = 120.0;
/// The feet stay this far above the tip of the pointer.
const RIDE_GAP: f32 = 6.0;
/// Where a character without a `carry` animation holds a stolen pointer: this far above its feet.
const HUG_HEIGHT: f32 = 44.0;
/// How far below the ground the taskbar goes at most, at any size of the bird.
const TASKBAR_HEIGHT: f32 = 60.0;
/// At any size of the bird, so that the text stays readable.
pub const NOTE_WIDTH: f32 = 164.0;
/// The same for a note with news.
pub const PANEL_WIDTH: f32 = 200.0;
/// How far in front of the pet's centre the beak holds a note, as a part of the frame width.
pub(super) const NOTE_HOLD: f32 = 0.22;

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
    pub(super) fn scale(&self) -> f32 {
        self.character.scale
    }

    /// Higher than wide, as a phone or a monitor on its side.
    pub(super) fn is_upright(&self) -> bool {
        self.area.ground - self.area.top > self.area.right - self.area.left
    }

    /// Ledges on this monitor that are wide enough and have room for the pet.
    pub(super) fn usable_ledges(&self) -> Vec<Ledge> {
        let (area, s) = (self.area, self.scale());
        (self.ledges)()
            .into_iter()
            .map(|l| Ledge { left: l.left.max(area.left), right: l.right.min(area.right), ..l })
            .filter(|l| l.right - l.left >= MIN_LEDGE_WIDTH * s)
            .filter(|l| l.y >= area.top + HEADROOM * s && l.y <= area.ground - 30.0 * s)
            .collect()
    }

    /// How far left and right the pet's centre may go while standing.
    pub(super) fn walkway(&self, perch: Option<Ledge>) -> (f32, f32) {
        let (left, right, margin) = match perch {
            Some(l) => (l.left, l.right, LEDGE_MARGIN * self.scale()),
            // Half a frame keeps the whole bird on the screen.
            None => (self.area.left, self.area.right, self.character.width as f32 / 2.0),
        };
        (left + margin, (right - margin).max(left + margin))
    }

    /// Distance from the pet's centre to the note it pulls.
    pub(super) fn note_hold(&self) -> f32 {
        self.character.width as f32 * NOTE_HOLD
    }

    /// How far from the side of the screen the pet's centre is once a whole note of this width is in
    /// the screen, and how far it can go.
    pub(super) fn note_room(&self, width: f32) -> (f32, f32) {
        (width * self.character.display_scale + self.note_hold(), self.walkway(None).1 - self.area.left)
    }

    /// Where the feet go when the pet sits on the pointer, if there is room for it.
    pub(super) fn pointer_seat(&self) -> Option<(f32, f32)> {
        let (x, y) = self.pointer?;
        self.room_at(x, y - RIDE_GAP * self.scale())
    }

    /// Where the pet holds a stolen pointer, relative to its feet.
    pub(super) fn grip(&self, faces_left: bool) -> (f32, f32) {
        let (x, y) = self.character.grip.unwrap_or((0.0, -HUG_HEIGHT * self.scale()));
        (if faces_left { -x } else { x }, y)
    }

    /// The pointer is over this monitor, and no higher above the ground than `reach`.
    pub(super) fn pointer_is_low(&self, reach: f32) -> bool {
        self.pointer.is_some_and(|(x, y)| {
            let above = self.area.ground - y;
            let lowest = -TASKBAR_HEIGHT * self.character.display_scale;
            (self.area.left..self.area.right).contains(&x) && (lowest..=reach * self.scale()).contains(&above)
        })
    }

    /// Where the feet go when the pet takes the pointer.
    pub(super) fn pointer_hug(&self, faces_left: bool) -> Option<(f32, f32)> {
        let (pointer, (x, y)) = (self.pointer?, self.grip(faces_left));
        self.room_at(pointer.0 - x, pointer.1 - y)
    }

    pub(super) fn room_at(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let (low, high) = self.walkway(None);
        let fits = (low..=high).contains(&x)
            && (self.area.top + HEADROOM * self.scale()..=self.area.ground).contains(&y);
        fits.then_some((x, y))
    }
}
