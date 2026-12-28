//! The bird on a phone: turns fingers into petting, pokes and throws, and says what to show and play.

use vipet_core::behavior::{Activity, Event, Pet, Rng, World};
use vipet_core::character::{Character, Image, Result, Source};
use vipet_core::props::Feather;
use vipet_core::scenery::Area;
use vipet_core::settings::{Clingy, fit_size};

/// Seconds that a finger must rest on the bird to pick it up.
const HOLD: f32 = 0.3;
/// A finger that moves further than this before that is petting the bird.
const SLOP: f32 = 12.0;
/// The art has 256 pixels for 128 points. More than that costs memory and shows nothing new.
const MOST_DETAIL: f32 = 2.0;
/// The bird stays down when there is less room than this above a higher ground.
const LEAST_ROOM: f32 = 130.0;
/// These need a mouse pointer or are never shown here, so they need no space in the window.
const UNUSED: [&str; 2] = ["carry", "chase"];

struct Press {
    start: (f32, f32),
    age: f32,
    rubs: bool,
    /// From the finger to the bird's feet, once it is picked up.
    offset: Option<(f32, f32)>,
}

pub struct Step {
    /// Top left corner of the picture on the screen.
    pub x: f32,
    pub y: f32,
    /// Seconds until the next step is due.
    pub next: f32,
    pub new_picture: bool,
    /// Sample rate and channels of a sound to play now.
    pub sound: Option<(u32, u16)>,
    /// Top left corner of the feather on the screen, and its opacity.
    pub feather: Option<(f32, f32, f32)>,
}

pub struct Companion {
    character: Character,
    pet: Pet,
    area: Area,
    /// Screen pixels for each pixel of the character. All else in here is in the character's pixels.
    zoom: f32,
    /// The part of each frame that the bird ever uses: columns cut on both sides, first row, last row + 1.
    /// The window blocks what is behind it, so it must not be larger than needed.
    crop: (usize, usize, usize),
    finger: Option<(f32, f32)>,
    press: Option<Press>,
    /// Animation, frame and direction that are on the screen.
    shown: Option<(&'static str, usize, bool)>,
    sound: Vec<u8>,
    /// In percent.
    volume: u8,
    chirps: bool,
    /// Only one: from Android 12, two that overlap would block touches to the app behind them.
    feather: Option<Feather>,
}

fn used_part(character: &Character) -> (usize, usize, usize) {
    let (width, height) = (character.width as usize, character.height as usize);
    let (mut side, mut top, mut bottom) = (width / 2, height, 0);
    for (_, animation) in character.animations().filter(|(name, _)| !UNUSED.contains(name)) {
        for (i, pixel) in animation.frames.iter().flat_map(|f| f.bgra.as_chunks::<4>().0.iter().enumerate()) {
            if pixel[3] > 0 {
                let (x, y) = (i % width, i / width);
                side = side.min(x).min(width - 1 - x);
                (top, bottom) = (top.min(y), bottom.max(y + 1));
            }
        }
    }
    if top < bottom { (side, top, bottom) } else { (0, 0, height) }
}

impl Companion {
    /// `density` is screen pixels per point, and `size` is in percent.
    /// `area` is left, top, right and ground, in screen pixels.
    pub fn new(density: f32, size: i32, seed: u64, area: [f32; 4]) -> Result<Self> {
        let detail = density.min(MOST_DETAIL);
        let zoom = density / detail;
        let character = Character::load(&Source::BuiltIn, detail, fit_size(size as i64))?;
        let area = scaled(area, zoom);
        let mut pet = Pet::new(&area, &character, Rng::new(seed));
        // No pointer to be clingy about, and no window for notes yet.
        pet.clingy = Clingy::Off;
        pet.sheds = true;
        let crop = used_part(&character);
        Ok(Self {
            character, pet, area, zoom, crop,
            finger: None, press: None, shown: None, sound: Vec::new(), volume: 100, chirps: false, feather: None,
        })
    }

    /// In percent. It also changes `picture_size`.
    pub fn set_size(&mut self, size: i32) -> Result<()> {
        let old = self.character.scale;
        self.character = Character::load(&Source::BuiltIn, self.character.display_scale, fit_size(size as i64))?;
        self.crop = used_part(&self.character);
        self.shown = None;
        self.feather = None; // Its picture has another size now.
        if let Some(offset) = self.press.as_mut().and_then(|p| p.offset.as_mut()) {
            // The finger still holds it by the same spot.
            let change = self.character.scale / old;
            *offset = (offset.0 * change, offset.1 * change);
        }
        self.pet.resized(&World {
            area: self.area,
            character: &self.character,
            pointer: self.finger,
            pointer_busy: false,
            ledges: &Vec::new,
        });
        Ok(())
    }

    /// Of the pictures from `draw`, in their own pixels.
    pub fn picture_size(&self) -> (usize, usize) {
        let (side, top, bottom) = self.crop;
        (self.character.width as usize - 2 * side, bottom - top)
    }

    /// After the screen was turned, or when the ground is now a keyboard, the Dock, or the bottom again.
    pub fn set_area(&mut self, area: [f32; 4]) {
        let (old, new) = (self.area, scaled(area, self.zoom));
        let scale = self.character.scale;
        let turned = (old.left, old.right) != (new.left, new.right);
        if !turned && new.ground < old.ground && new.ground - new.top < LEAST_ROOM * scale {
            return;
        }
        self.area = new;
        if turned || self.feather.as_mut().is_some_and(|feather| !feather.ground_moved(new.ground - old.ground)) {
            self.feather = None;
        }
        let world = World {
            area: new,
            character: &self.character,
            pointer: None,
            pointer_busy: false,
            ledges: &Vec::new,
        };
        if turned {
            self.pet.screen_turned(&world);
        } else if new.ground != old.ground {
            self.pet.ground_moved(&world);
        }
    }

    pub fn set_paused(&mut self, paused: bool) {
        if paused != self.pet.is_paused() {
            self.pet.set_paused(paused);
        }
    }

    /// In percent.
    pub fn set_volume(&mut self, volume: i32) {
        self.volume = volume.clamp(0, 100) as u8;
    }

    /// Makes a sound with the next step, so that the user hears the volume.
    pub fn chirp(&mut self) {
        self.chirps = true;
    }

    /// As when the screen goes off.
    pub fn drop_feather(&mut self) {
        self.feather = None;
    }

    /// Of the picture from `draw_feather`, in its own pixels. It is 0 x 0 for a bird without feathers.
    pub fn feather_size(&self) -> (usize, usize) {
        self.character.feather.as_ref().map_or((0, 0), |image| (image.width, image.height))
    }

    pub fn finger_down(&mut self, x: f32, y: f32) {
        let at = (x / self.zoom, y / self.zoom);
        self.finger = Some(at);
        self.press = Some(Press { start: at, age: 0.0, rubs: false, offset: None });
    }

    pub fn finger_moved(&mut self, x: f32, y: f32) {
        let at = (x / self.zoom, y / self.zoom);
        let Some(press) = &mut self.press else {
            return;
        };
        self.finger = Some(at);
        let moved = (at.0 - press.start.0).hypot(at.1 - press.start.1);
        press.rubs |= press.offset.is_none() && moved > SLOP * self.character.display_scale;
    }

    /// `on_purpose` is false when Android takes the touch away.
    pub fn finger_up(&mut self, on_purpose: bool) {
        self.finger = None;
        let Some(press) = self.press.take() else {
            return;
        };
        if press.offset.is_some() {
            self.pet.release(&self.character);
        } else if on_purpose && !press.rubs {
            self.pet.poke(&self.character);
        }
    }

    pub fn step(&mut self, seconds: f32) -> Step {
        // Capped, so that the bird does not jump after the phone was asleep.
        let dt = seconds.clamp(0.0, 1.0);
        self.pick_up(dt);
        self.pet.update(dt, &World {
            area: self.area,
            character: &self.character,
            pointer: self.finger,
            pointer_busy: false,
            ledges: &Vec::new,
        });
        if let (Some(at), Some(offset)) = (self.finger, self.press.as_ref().and_then(|p| p.offset)) {
            self.pet.drag_to(at.0 + offset.0, at.1 + offset.1);
        }

        // The feather of a small bird does not fall slower, or it would fade before it is down.
        let scale = self.character.scale.max(self.character.display_scale);
        if self.feather.as_mut().is_some_and(|feather| !feather.update(dt, scale)) {
            self.feather = None;
        }
        let sound = self.take_events();

        let (name, frame) = self.pet.picture(&self.character);
        let picture = (name, frame, self.pet.faces_left);
        let new_picture = self.shown.replace(picture) != Some(picture);
        let (side, top, _) = self.crop;
        let left = self.pet.x - (self.character.width / 2) as f32 + side as f32;
        let above = self.pet.feet(&self.character) - self.character.baseline as f32 + top as f32;
        Step {
            x: (left * self.zoom).round(),
            y: (above * self.zoom).round(),
            next: self.next_step_in(),
            new_picture,
            sound,
            feather: self.feather.map(|f| ((f.x * self.zoom).round(), (f.y * self.zoom).round(), f.opacity())),
        }
    }

    /// Picks the bird up when the finger has rested on it for long enough.
    fn pick_up(&mut self, dt: f32) {
        let (Some(at), Some(press)) = (self.finger, &mut self.press) else {
            return;
        };
        press.age += dt;
        if press.offset.is_none() && !press.rubs && press.age >= HOLD {
            // It may have walked or flown on since the finger came down; then it comes back to the finger.
            let reach = self.character.width as f32 / 2.0;
            let offset = (self.pet.x - at.0, self.pet.y - at.1);
            press.offset = Some((offset.0.clamp(-reach, reach), offset.1.clamp(0.0, reach * 2.0)));
            self.pet.grab();
        }
    }

    fn next_step_in(&self) -> f32 {
        let next = self.pet.next_update_in(&self.character);
        // Slow movements look the same with half the steps, which saves battery.
        let slow = matches!(self.pet.activity, Activity::Walk);
        let next = if slow { next.max(1.0 / 30.0) } else { next };
        let next = self.feather.map_or(next, |feather| next.min(feather.next_update_in()));
        match &self.press {
            Some(press) if press.offset.is_none() && !press.rubs => next.min((HOLD - press.age).max(0.005)),
            _ => next,
        }
    }

    /// Lets a feather fall, and returns the sample rate and channels of a sound.
    fn take_events(&mut self) -> Option<(u32, u16)> {
        let mut chosen = None;
        if std::mem::take(&mut self.chirps) {
            chosen = self.character.sound("chirp", 0.0);
        }
        for event in self.pet.take_events() {
            match event {
                Event::Sound(name, choice) => chosen = self.character.sound(name, choice).or(chosen),
                Event::Feather { x, y } => {
                    if let Some(image) = &self.character.feather {
                        let size = (image.width as f32, image.height as f32);
                        self.feather = Some(Feather::new((x, y), size, self.area.ground));
                    }
                }
                Event::Note { .. } | Event::News => {}
            }
        }
        let sound = chosen?;
        self.sound = sound.at_volume(self.volume)[sound.samples.clone()].to_vec();
        Some((sound.rate, sound.channels))
    }

    pub fn take_sound(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.sound)
    }

    /// Writes the picture of the last step as premultiplied RGBA.
    pub fn draw(&self, target: &mut [u8]) {
        let Some((name, frame, mirrored)) = self.shown else {
            return;
        };
        copy(&self.character.animation(name).frames[frame], self.crop, mirrored, target);
    }

    /// The same for the feather.
    pub fn draw_feather(&self, target: &mut [u8]) {
        if let Some(image) = &self.character.feather {
            copy(image, (0, 0, image.height), false, target);
        }
    }
}

/// `crop` is as in `Companion`.
fn copy(image: &Image, (side, top, bottom): (usize, usize, usize), mirrored: bool, target: &mut [u8]) {
    let columns = side * 4..(image.width - side) * 4;
    let rows = image.bgra.chunks_exact(image.width * 4).take(bottom).skip(top);
    for (to, from) in target.chunks_exact_mut(columns.len()).zip(rows) {
        let (to, from) = (to.as_chunks_mut::<4>().0, from[columns.clone()].as_chunks::<4>().0);
        for (i, t) in to.iter_mut().enumerate() {
            let [b, g, r, a] = from[if mirrored { from.len() - 1 - i } else { i }];
            *t = [r, g, b, a];
        }
    }
}

fn scaled([left, top, right, ground]: [f32; 4], zoom: f32) -> Area {
    Area { left: left / zoom, top: top / zoom, right: right / zoom, ground: ground / zoom }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A phone with 1080 x 2160 pixels, 3 for each point.
    const PHONE: [f32; 4] = [0.0, 72.0, 1080.0, 2016.0];
    const STEP: f32 = 1.0 / 60.0;

    fn bird() -> Companion {
        Companion::new(3.0, 100, 4242, PHONE).unwrap()
    }

    fn run(bird: &mut Companion, seconds: f32) -> Step {
        for _ in 0..(seconds / STEP) as usize {
            bird.step(STEP);
        }
        bird.step(STEP)
    }

    /// The middle of the bird's body on the screen.
    fn body(bird: &Companion) -> (f32, f32) {
        (bird.pet.x * bird.zoom, (bird.pet.y - 45.0 * bird.character.scale) * bird.zoom)
    }

    #[test]
    fn stays_on_every_screen_and_never_does_what_needs_a_mouse() {
        let small = [0.0, 24.0, 320.0, 480.0];
        for (density, size, area) in [(3.0, 100, PHONE), (1.0, 50, small), (1.0, 100, small), (3.5, 75, [140.0, 80.0, 3000.0, 1360.0])] {
            let mut bird = Companion::new(density, size, 99, area).unwrap();
            let (width, height) = bird.picture_size();
            let (width, height) = (width as f32 * bird.zoom, height as f32 * bird.zoom);
            for _ in 0..200_000 {
                let step = bird.step(STEP);
                assert!(step.x >= area[0] - 1.0 && step.x + width <= area[2] + 1.0, "x is {}", step.x);
                assert!(step.y + height <= area[3] + 20.0 * density && step.y > area[1] - 60.0 * density, "y is {}", step.y);
                assert!(step.next > 0.0);
                assert!(!matches!(
                    bird.pet.activity,
                    Activity::Follow | Activity::Chase | Activity::Ride | Activity::Steal | Activity::Fetch
                ));
            }
        }
    }

    #[test]
    fn the_window_is_smaller_than_the_frames_and_loses_nothing() {
        let bird = bird();
        let (width, height) = bird.picture_size();
        println!("{width} x {height} of {} x {}", bird.character.width, bird.character.height);
        assert!(width * height < (bird.character.width * bird.character.height) as usize);
        let (side, top, bottom) = bird.crop;
        for (_, animation) in bird.character.animations().filter(|(name, _)| !UNUSED.contains(name)) {
            for frame in &animation.frames {
                for (i, pixel) in frame.bgra.as_chunks::<4>().0.iter().enumerate() {
                    let (x, y) = (i % frame.width, i / frame.width);
                    let inside = (side..frame.width - side).contains(&x) && (top..bottom).contains(&y);
                    assert!(inside || pixel[3] == 0);
                }
            }
        }
    }

    #[test]
    fn a_new_size_changes_the_window_at_once_and_the_feet_stay() {
        let mut bird = bird();
        bird.set_paused(true);
        run(&mut bird, 3.0);
        let (full, feet) = (bird.picture_size(), bird.pet.y);
        for (size, real) in [(75, 75), (10, 50), (900, 100)] {
            bird.set_size(size).unwrap();
            let now = bird.picture_size();
            for (now, full) in [(now.0, full.0), (now.1, full.1)] {
                assert!((now as f32 - (full * real) as f32 / 100.0).abs() <= 3.0, "{now} of {full} at {size}%");
            }
            let step = bird.step(STEP);
            assert!(step.new_picture);
            bird.draw(&mut vec![0; now.0 * now.1 * 4]);
            assert_eq!(bird.pet.y, feet);
            assert!((step.y + now.1 as f32 * bird.zoom - PHONE[3]).abs() <= 24.0 * real as f32 / 100.0 * 3.0);
        }
    }

    #[test]
    fn a_small_bird_can_be_tapped_petted_held_and_resized_in_the_hand() {
        let mut bird = Companion::new(3.0, 50, 4242, PHONE).unwrap();
        bird.step(STEP);
        let (x, y) = body(&bird);
        bird.finger_down(x, y);
        // A finger trembles as much on a small bird.
        bird.finger_moved(x + 30.0, y);
        run(&mut bird, 0.1);
        bird.finger_up(true);
        assert_eq!(bird.pet.activity, Activity::Surprised);

        run(&mut bird, 1.0);
        let (x, y) = body(&bird);
        bird.finger_down(x, y);
        for i in 0..60 {
            bird.finger_moved(body(&bird).0 + if i / 4 % 2 == 0 { 45.0 } else { -45.0 }, y);
            bird.step(STEP);
        }
        assert_eq!(bird.pet.activity, Activity::Happy);
        bird.finger_up(true);

        let (x, y) = body(&bird);
        bird.finger_down(x, y);
        run(&mut bird, 0.4);
        assert!(bird.pet.is_held());
        for size in [100, 75] {
            bird.set_size(size).unwrap();
            bird.step(STEP);
            assert!(bird.pet.is_held());
            let (now_x, now_y) = body(&bird);
            assert!((now_x - x).hypot(now_y - y) < 5.0, "it left the finger at {size}%");
        }
        bird.finger_up(true);
        assert_eq!(bird.pet.activity, Activity::Fall);
    }

    #[test]
    fn a_tap_surprises_it_and_three_annoy_it() {
        let mut bird = bird();
        bird.step(STEP);
        for expected in [Activity::Surprised, Activity::Surprised, Activity::Annoyed] {
            let (x, y) = body(&bird);
            bird.finger_down(x, y);
            run(&mut bird, 0.1);
            bird.finger_up(true);
            assert_eq!(bird.pet.activity, expected);
            assert!(bird.step(STEP).sound.is_some());
            assert!(!bird.take_sound().is_empty());
            run(&mut bird, 0.2);
        }
    }

    #[test]
    fn a_finger_that_rubs_pets_it_and_never_picks_it_up() {
        let mut bird = bird();
        bird.step(STEP);
        let (x, y) = body(&bird);
        bird.finger_down(x, y);
        for i in 0..90 {
            let sweep = (i % 12) as f32;
            let away = if sweep < 6.0 { sweep } else { 12.0 - sweep } * 25.0 - 75.0;
            bird.finger_moved(body(&bird).0 + away, y);
            bird.step(STEP);
            assert!(!bird.pet.is_held());
        }
        assert_eq!(bird.pet.activity, Activity::Happy);
        bird.finger_up(true);
        assert_eq!(bird.pet.activity, Activity::Happy, "letting go is not a tap");
    }

    #[test]
    fn a_finger_that_rests_picks_it_up_and_can_throw_it() {
        let mut bird = bird();
        bird.step(STEP);
        let (x, y) = body(&bird);
        bird.finger_down(x, y);
        run(&mut bird, 0.4);
        assert!(bird.pet.is_held());
        for i in 0..30 {
            bird.finger_moved(x, y - 30.0 * i as f32);
            bird.step(STEP);
        }
        assert!((body(&bird).1 - (y - 870.0)).abs() < 5.0, "it follows the finger");
        bird.finger_up(true);
        assert_eq!(bird.pet.activity, Activity::Fall);
        run(&mut bird, 10.0);
        assert!(!bird.pet.is_held());
    }

    #[test]
    fn a_touch_that_android_takes_away_lets_go_without_a_poke() {
        let mut bird = bird();
        bird.step(STEP);
        let before = bird.pet.activity;
        let (x, y) = body(&bird);
        bird.finger_down(x, y);
        bird.finger_up(false);
        assert_eq!(bird.pet.activity, before);
        bird.finger_down(x, y);
        run(&mut bird, 0.4);
        bird.finger_up(false);
        assert_eq!(bird.pet.activity, Activity::Fall);
    }

    /// Taps it three times and waits for the feather that it loses then.
    fn annoyed() -> Companion {
        let mut bird = bird();
        bird.step(STEP);
        for _ in 0..3 {
            let (x, y) = body(&bird);
            bird.finger_down(x, y);
            bird.step(STEP);
            bird.finger_up(true);
            run(&mut bird, 0.2);
        }
        for _ in 0..600 {
            if bird.step(STEP).feather.is_some() {
                return bird;
            }
        }
        panic!("no feather within ten seconds");
    }

    #[test]
    fn an_annoyed_bird_loses_a_feather_that_falls_and_fades() {
        let mut bird = annoyed();
        let (width, height) = bird.feather_size();
        let mut picture = vec![0; width * height * 4];
        bird.draw_feather(&mut picture);
        assert!(picture.iter().any(|&v| v > 0));
        let first = bird.step(STEP).feather.unwrap();
        let (mut falling, mut seconds, mut last) = (0.0, 0.0, first);
        while let Some(now) = bird.step(STEP).feather {
            seconds += STEP;
            falling += if now.1 > last.1 { STEP } else { 0.0 };
            assert!(now.1 >= last.1 && now.1 + height as f32 * bird.zoom <= PHONE[3] + 1.0, "{now:?}");
            last = now;
            // Another flight may lose another one.
            if seconds > 11.0 || bird.pet.activity == Activity::Idle && last.2 == 0.0 { break; }
        }
        assert!(falling > 0.5 && last.1 - first.1 > 200.0, "fell for {falling} steps from {first:?} to {last:?}");
    }

    #[test]
    fn a_feather_falls_smoothly_beside_a_sleeping_bird_and_is_gone_when_it_should_be() {
        for forget in [
            |bird: &mut Companion| bird.drop_feather(),
            |bird: &mut Companion| bird.set_size(50).unwrap(),
            |bird: &mut Companion| bird.set_area([0.0, 72.0, 2016.0, 1080.0]),
        ] {
            let mut bird = annoyed();
            bird.set_paused(true);
            assert!(bird.step(STEP).next <= 1.0 / 40.0);
            forget(&mut bird);
            assert_eq!(bird.step(STEP).feather, None);
        }
    }

    #[test]
    fn a_feather_follows_the_ground() {
        let [left, top, right, bottom] = PHONE;
        let keyboard = [left, top, right, bottom - 800.0];
        let mut bird = bird();
        bird.set_paused(true);
        bird.set_area(keyboard);
        run(&mut bird, 5.0);
        let size = (bird.feather_size().0 as f32, bird.feather_size().1 as f32);
        let ground = bird.area.ground;
        bird.feather = Some(Feather::new((100.0, ground - 20.0), size, ground));
        run(&mut bird, 2.0);
        let lying = bird.step(STEP).feather.unwrap().1;
        bird.set_area(PHONE);
        run(&mut bird, 1.0);
        assert!(bird.step(STEP).feather.unwrap().1 > lying + 50.0, "it falls on");
        bird.set_area(keyboard);
        assert!(bird.step(STEP).feather.is_none(), "not on the keyboard");
    }

    #[test]
    fn the_feather_of_the_smallest_bird_falls_as_fast_as_that_of_the_largest() {
        let fallen = |size: i32| {
            let mut bird = bird();
            bird.set_size(size).unwrap();
            bird.set_paused(true);
            run(&mut bird, 3.0);
            bird.feather = Some(Feather::new((100.0, 100.0), (10.0, 10.0), bird.area.ground));
            let first = bird.step(STEP).feather.unwrap().1;
            run(&mut bird, 5.0);
            bird.step(STEP).feather.unwrap().1 - first
        };
        let (small, large) = (fallen(50), fallen(100));
        assert!((small - large).abs() < 10.0 && large > 600.0, "{small} and {large}");
    }

    #[test]
    fn the_volume_changes_the_sound_and_a_chirp_can_be_asked_for() {
        let mut bird = bird();
        bird.set_paused(true);
        run(&mut bird, 3.0);
        let mut loudest = |volume: i32| {
            bird.set_volume(volume);
            bird.chirp();
            assert!(bird.step(STEP).sound.is_some());
            assert!(bird.step(STEP).sound.is_none(), "only once");
            let samples = bird.take_sound();
            samples.as_chunks::<2>().0.iter().map(|s| i16::from_le_bytes(*s).unsigned_abs()).max().unwrap()
        };
        let (off, normal, full) = (loudest(0), loudest(70), loudest(900));
        assert!(off == 0 && normal > 5000 && full > 2 * normal, "{off}, {normal}, {full}");
    }

    #[test]
    fn turning_the_phone_brings_it_to_the_new_ground() {
        let mut bird = bird();
        bird.set_paused(true);
        run(&mut bird, 3.0);
        for area in [[0.0, 72.0, 2016.0, 1080.0], PHONE] {
            bird.set_area(area);
            let step = bird.step(STEP);
            assert_eq!(bird.pet.y * bird.zoom, area[3]);
            assert!(step.x + bird.picture_size().0 as f32 * bird.zoom <= area[2] + 1.0);
        }
    }

    #[test]
    fn turning_the_phone_during_a_flight_keeps_the_bird_on_the_screen() {
        let wide = [0.0, 72.0, 2016.0, 1080.0];
        let mut bird = bird();
        for moment in 1..=12 {
            for after in [wide, PHONE] {
                while bird.pet.activity != Activity::Fly {
                    bird.step(STEP);
                }
                run(&mut bird, moment as f32 * 0.2);
                bird.set_area(after);
                for _ in 0..600 {
                    bird.step(STEP);
                    let (x, y) = (bird.pet.x * bird.zoom, bird.pet.y * bird.zoom);
                    assert!((after[0]..=after[2]).contains(&x) && (after[1]..=after[3] + 1.0).contains(&y),
                        "{moment}: at {x} {y} in {after:?}");
                }
            }
        }
    }

    #[test]
    fn a_keyboard_or_the_dock_becomes_its_ground_without_a_jump() {
        let [left, top, right, bottom] = PHONE;
        let mut bird = bird();
        let mut last = bird.step(STEP).y;
        for round in 0..40 {
            // The first wait differs, so that it is standing, flying or falling when the ground moves.
            for (ground, seconds) in [
                (bottom, round as f32 * 0.7), (bottom - 850.0, 0.2), (bottom, 0.3), (bottom - 850.0, 9.0),
                (bottom - 270.0, 9.0), (bottom, 9.0),
            ] {
                bird.set_area([left, top, right, ground]);
                for i in 0..(seconds / STEP) as usize {
                    let y = bird.step(STEP).y;
                    assert!((y - last).abs() < 75.0, "round {round}: from {last} to {y} while {:?}", bird.pet.activity);
                    last = y;
                    if i > 300 {
                        assert!(bird.pet.y * bird.zoom <= ground + 0.1, "round {round}: below the ground");
                    }
                }
            }
        }
    }

    fn moves_the_height_slider(size: i32) {
        let [left, top, right, bottom] = PHONE;
        let mut bird = Companion::new(3.0, size, 5, PHONE).unwrap();
        for round in 0..20 {
            // The wait differs, so that it is standing, flying or falling when the ground moves.
            run(&mut bird, round as f32 * 0.7);
            let mut last = bird.step(STEP).y;
            // One step of the slider is 4 points, and the finger may stop at each.
            for step in (0..=60).chain((0..60).rev()) {
                let ground = bottom - step as f32 * 12.0;
                bird.set_area([left, top, right, ground]);
                for _ in 0..if step == 60 || step == 0 { 600 } else { 2 } {
                    let y = bird.step(STEP).y;
                    assert!((y - last).abs() < 75.0, "round {round}, step {step}: from {last} to {y}");
                    last = y;
                }
                assert!(step != 60 && step != 0 || bird.pet.y * bird.zoom <= ground + 0.1, "below the ground");
            }
        }
    }

    #[test]
    fn a_small_bird_follows_the_height_slider_without_a_jump() {
        moves_the_height_slider(50);
    }

    #[test]
    fn a_medium_bird_follows_the_height_slider_without_a_jump() {
        moves_the_height_slider(75);
    }

    #[test]
    fn a_big_bird_follows_the_height_slider_without_a_jump() {
        moves_the_height_slider(100);
    }

    #[test]
    fn it_stays_down_when_a_keyboard_leaves_no_room() {
        let mut bird = Companion::new(3.0, 100, 5, [0.0, 72.0, 2016.0, 1080.0]).unwrap();
        bird.set_area([0.0, 72.0, 2016.0, 300.0]);
        assert_eq!(bird.area.ground * bird.zoom, 1080.0);
    }

    #[test]
    fn a_napping_bird_hardly_uses_the_battery() {
        let mut bird = bird();
        bird.set_paused(true);
        run(&mut bird, 3.0);
        assert_eq!(bird.pet.activity, Activity::Sleep);
        let (mut time, mut steps) = (0.0, 0);
        while time < 60.0 {
            let next = bird.step(0.0).next;
            bird.step(next);
            time += next;
            steps += 1;
        }
        assert!(steps < 120, "{steps} steps in a minute");
    }

    #[test]
    fn pictures_are_rgba_and_mirrored_when_it_faces_left() {
        let mut bird = bird();
        bird.step(STEP);
        let (width, height) = bird.picture_size();
        let (name, frame, _) = bird.shown.unwrap();
        let mut pictures = [vec![0; width * height * 4], vec![0; width * height * 4]];
        for (picture, mirrored) in pictures.iter_mut().zip([false, true]) {
            bird.shown = Some((name, frame, mirrored));
            bird.draw(picture);
        }
        let row = width * 4;
        for (a, b) in pictures[0].chunks_exact(row).zip(pictures[1].chunks_exact(row)) {
            assert!(a.as_chunks::<4>().0.iter().eq(b.as_chunks::<4>().0.iter().rev()));
        }
        // The masked lovebird is blue: far more blue than red.
        let sum = |c: usize| pictures[0].iter().skip(c).step_by(4).map(|&v| v as u64).sum::<u64>();
        assert!(sum(2) > sum(0));
    }
}
