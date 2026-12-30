use super::flight::MAX_THROW_SPEED;
use super::world::HEADROOM;
use super::*;
use crate::character::Source;
use std::path::Path;

const AREA: Area = Area { left: 0.0, right: 1000.0, top: 0.0, ground: 700.0 };
const SHELF: Ledge = Ledge { window: 7, origin: 200.0, left: 200.0, right: 800.0, y: 300.0 };
const STEP: f32 = 1.0 / 60.0;

fn green_lovebird() -> Character {
    sized(100)
}

fn sized(size: u8) -> Character {
    Character::load(&Source::Folder(Path::new(env!("CARGO_MANIFEST_DIR")).join("../characters/green-lovebird")), 1.0, size).unwrap()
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
fn flies_often_without_jumps_or_leaving_the_screen() {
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
    pet.release(&c);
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
        pet.release(&c);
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
    pet.release(&c);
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
    let c = Character::load(&Source::Folder(dir.clone()), 1.0, 100).unwrap();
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
    pet.fetch_note(false, &World { area: AREA, character: c, pointer: Some(FAR_AWAY), pointer_busy: false, ledges: &Vec::new });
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

#[test]
fn it_still_gets_its_note_when_the_ground_moves_on_the_way() {
    let c = green_lovebird();
    let mut pet = fetching(&c, 500.0);
    assert!(pet.activity == Activity::Fly && pet.is_fetching());
    let area = Area { ground: 500.0, ..AREA };
    let world = World { area, character: &c, pointer: None, pointer_busy: false, ledges: &Vec::new };
    pet.ground_moved(&world);
    for _ in 0..1200 {
        pet.update(STEP, &world);
        if pet.activity == Activity::Note {
            return;
        }
    }
    panic!("it is {:?} at {}", pet.activity, pet.x);
}

#[test]
fn birds_of_every_size_live_on_the_screen_and_walk_without_sliding() {
    for size in [50, 75] {
        let (c, part) = (sized(size), size as f32 / 100.0);
        let half = c.width as f32 / 2.0;
        assert!((c.walk_speed / green_lovebird().walk_speed - part).abs() < 0.01);
        let mut pet = Pet::new(&AREA, &c, Rng::new(size as u64 * 7919));
        let (mut on_window, mut highest_hop) = (0, 0.0f32);
        for i in 0..216_000 {
            let (before, activity) = (pet.x, pet.activity);
            step_near(&mut pet, &c, STEP, &[SHELF], wandering_pointer(i));
            let past_the_side = if pet.is_fetching() { half * 2.0 } else { 0.0 };
            assert!((half - past_the_side..=1000.0 - half + past_the_side).contains(&pet.x), "x is {}", pet.x);
            assert!((HEADROOM * part..=700.0).contains(&pet.y), "y is {}", pet.y);
            if activity == Activity::Walk && pet.activity == Activity::Walk {
                assert!((pet.x - before).abs() <= c.walk_speed * STEP + 0.01, "its feet slide");
            }
            highest_hop = highest_hop.max(pet.y - pet.feet(&c));
            on_window += pet.perch.is_some() as u32;
        }
        assert!(on_window > 0);
        assert!((highest_hop - HOP_HEIGHT * part).abs() < 0.5, "hops {highest_hop} high");
    }
}

#[test]
fn a_new_size_at_any_moment_keeps_it_on_the_screen() {
    let sizes = [sized(50), sized(75), sized(100)];
    let mut met = [0; Activity::Ride as usize + 1];
    for seed in 1..=3 {
        let mut c = &sizes[2];
        let mut pet = Pet::new(&AREA, c, Rng::new(seed * 7919));
        pet.clingy = Clingy::Needy;
        for i in 0..432_000 {
            let pointer = pet.carries_pointer_to().unwrap_or(wandering_pointer(i));
            let before = (pet.x, pet.y);
            // The second one often meets the fall that the first one caused.
            if matches!(i % 97, 0 | 10) {
                met[pet.activity as usize] += 1;
                c = &sizes[(i / 10 + i / 5000) % 3];
                pet.resized(&World { area: AREA, character: c, pointer: Some(pointer), pointer_busy: false, ledges: &|| vec![SHELF] });
                assert_eq!(pet.y, before.1, "its feet stay where they are");
                assert!(pet.carries_pointer_to().is_none() && pet.pulls_note(c).is_none());
            }
            step_near(&mut pet, c, STEP, &[SHELF], pointer);
            let half = c.width as f32 / 2.0;
            // A larger bird moves away from the side by what it grew.
            assert!((pet.x - before.0).abs() < 32.0 + 25.0, "from {} to {} while {:?}", before.0, pet.x, pet.activity);
            let past_the_side = if pet.is_fetching() { 128.0 } else { 0.0 };
            assert!((half - past_the_side..=1000.0 - half + past_the_side).contains(&pet.x), "{:?} at {}", pet.activity, pet.x);
            assert!((0.0..=700.0).contains(&pet.y), "y is {} while {:?}, after {before:?}", pet.y, pet.activity);
        }
    }
    for a in [
        Activity::Idle, Activity::Walk, Activity::Follow, Activity::Hop, Activity::Sleep, Activity::Fly, Activity::Fall,
        Activity::Fetch, Activity::Drag, Activity::Return, Activity::Ride,
    ] {
        assert!(met[a as usize] > 0, "never resized while {a:?}: {met:?}");
    }
}

#[test]
fn a_new_size_while_it_gets_a_note_does_not_make_it_jump() {
    let sizes = [sized(100), sized(50)];
    for (from, to) in [(0, 1), (1, 0)] {
        for start in [100.0, 450.0, 900.0] {
            for wait in (0..900).step_by(20) {
                let mut pet = fetching(&sizes[from], start);
                for _ in 0..wait {
                    step(&mut pet, &sizes[from], STEP, &[]);
                }
                let mut last = pet.x;
                let world = World { area: AREA, character: &sizes[to], pointer: Some(FAR_AWAY), pointer_busy: false, ledges: &Vec::new };
                // The slider passes several steps on the way.
                for _ in 0..3 {
                    pet.resized(&world);
                    pet.update(STEP, &world);
                }
                for _ in 0..1200 {
                    step(&mut pet, &sizes[to], STEP, &[]);
                    assert!((pet.x - last).abs() < 32.0 + 25.0, "after {wait} steps from {last} to {}", pet.x);
                    last = pet.x;
                }
                assert!(!pet.is_outside() || pet.is_fetching());
            }
        }
    }
}

#[test]
fn held_birds_stay_in_the_hand_when_their_size_changes() {
    let c = sized(50);
    let mut pet = standing(Activity::Idle, &c);
    pet.grab();
    pet.drag_to(10.0, 300.0);
    pet.resized(&World { area: AREA, character: &c, pointer: None, pointer_busy: false, ledges: &Vec::new });
    assert_eq!((pet.is_held(), pet.x, pet.y), (true, 10.0, 300.0));
}

#[test]
fn notes_and_the_taskbar_do_not_shrink_with_the_bird() {
    let c = sized(50);
    for x in [100.0, 900.0] {
        let mut pet = fetching(&c, x);
        let mut note = None;
        while pet.is_fetching() {
            assert!(pet.clock < 60.0);
            note = pet.pulls_note(&c).or(note);
            step(&mut pet, &c, STEP, &[]);
        }
        let (edge, from_left) = note.unwrap();
        let far_edge = if from_left { edge - NOTE_WIDTH } else { edge + NOTE_WIDTH };
        assert!((0.0..=1000.0).contains(&far_edge), "the note ends at {far_edge}");
    }
    // At the bottom of the taskbar.
    chasing(&c, (900.0, 755.0));
}

#[test]
fn a_small_bird_can_run_across_the_whole_screen() {
    let c = sized(50);
    let area = Area { right: 1920.0, ..AREA };
    let mut pet = chasing(&c, (900.0, 720.0));
    (pet.x, pet.closest) = (32.0, f32::INFINITY);
    while pet.activity == Activity::Chase {
        let pointer = Some((1900.0, 720.0));
        pet.update(STEP, &World { area, character: &c, pointer, pointer_busy: false, ledges: &Vec::new });
    }
    assert_eq!(pet.activity, Activity::Steal);
}

/// How high flights go that the pet chose itself, as a part of the height above it, and the part of the time in the air.
fn heights(area: Area, size: u8, ledges: &[Ledge]) -> (Vec<f32>, f32) {
    let c = sized(size);
    let (mut heights, mut airborne) = (Vec::new(), 0);
    for seed in 1..=2 {
        let mut pet = Pet::new(&area, &c, Rng::new(seed * 7919));
        pet.clingy = Clingy::Off;
        let mut now: Option<(f32, f32)> = None;
        for _ in 0..432_000 {
            let chose = pet.activity == Activity::Idle;
            pet.update(STEP, &World { area, character: &c, pointer: None, pointer_busy: false, ledges: &|| ledges.to_vec() });
            let flies = pet.activity == Activity::Fly;
            airborne += flies as u32;
            if flies && chose && now.is_none() {
                let flight = pet.flight.as_ref().unwrap();
                now = Some((flight.from.1.min(flight.to.1), pet.y));
            } else if let Some((from, highest)) = &mut now {
                *highest = highest.min(pet.y);
                if !flies {
                    heights.push((*from - *highest) / (*from - area.top - HEADROOM * c.scale));
                    now = None;
                }
            }
        }
    }
    (heights, airborne as f32 / (2.0 * 432_000.0))
}

fn flies_high(right: f32, ground: f32, size: u8, ledges: &[Ledge], high: f32) {
    let (heights, airborne) = heights(Area { left: 0.0, right, top: 0.0, ground }, size, ledges);
    let share = heights.iter().filter(|h| **h >= 0.595).count() as f32 / heights.len() as f32;
    let (low, top) = heights.iter().fold((1.0f32, 0.0f32), |(a, b), h| (a.min(*h), b.max(*h)));
    println!("{right} x {ground} at {size}%, {} windows: {} flights, {share:.2} high, from {low:.2} to {top:.2}, {:.1}% in the air",
        ledges.len(), heights.len(), airborne * 100.0);
    assert!((share - high).abs() < 0.07, "{share} are high");
    assert!(low >= 0.34 && top <= 1.001, "from {low} to {top}");
    assert!(airborne < 0.25, "{airborne} of the time in the air");
}

// One test for each screen, so that they run side by side.
#[test]
fn flies_high_on_a_phone() {
    flies_high(360.0, 700.0, 75, &[], 0.85);
}

#[test]
fn flies_high_on_a_wide_screen() {
    flies_high(1920.0, 1040.0, 100, &[], 0.67);
}

#[test]
fn flies_high_between_the_ground_and_a_window() {
    flies_high(1920.0, 1040.0, 100, &[Ledge { window: 7, origin: 300.0, left: 300.0, right: 1500.0, y: 500.0 }], 0.67);
}

#[test]
fn flies_high_between_the_ground_and_a_window_near_the_top() {
    // More often than elsewhere, because even its lowest flights take it past most of the little room up there.
    flies_high(1920.0, 1040.0, 100, &[Ledge { window: 7, origin: 300.0, left: 300.0, right: 1500.0, y: 200.0 }], 0.8);
}

#[test]
fn takes_off_from_a_window_at_the_side_without_a_jump() {
    let ledge = Ledge { window: 7, origin: 0.0, left: 0.0, right: 900.0, y: 500.0 };
    for size in [50, 100] {
        let c = sized(size);
        for seed in 1..=200 {
            let mut pet = Pet::new(&AREA, &c, Rng::new(seed));
            pet.perch = Some(ledge);
            let ledges = || vec![ledge];
            let world = World { area: AREA, character: &c, pointer: None, pointer_busy: false, ledges: &ledges };
            (pet.x, pet.y) = (world.walkway(pet.perch).0, ledge.y);
            let before = pet.x;
            pet.begin(Activity::Idle, 1.0);
            pet.fly_somewhere(&world, None);
            pet.update(STEP, &world);
            assert!((pet.x - before).abs() < 6.0, "size {size}, seed {seed}: from {before} to {}", pet.x);
        }
    }
}

#[test]
fn an_annoyed_bird_stays_low_on_a_wide_screen() {
    let c = green_lovebird();
    let area = Area { left: 0.0, right: 1920.0, top: 0.0, ground: 1040.0 };
    let world = World { area, character: &c, pointer: None, pointer_busy: false, ledges: &Vec::new };
    for seed in 1..=50 {
        let mut pet = Pet::new(&area, &c, Rng::new(seed));
        pet.begin(Activity::Annoyed, 1.0);
        pet.fly_somewhere(&world, None);
        let mut highest = area.ground;
        while pet.activity == Activity::Fly {
            pet.update(STEP, &world);
            highest = highest.min(pet.y);
        }
        assert!(area.ground - highest < 100.0 * c.scale, "seed {seed}: {highest}");
    }
}

#[test]
fn a_loose_feather_survives_being_picked_up() {
    let c = green_lovebird();
    let world = World { area: AREA, character: &c, pointer: None, pointer_busy: false, ledges: &Vec::new };
    let mut pet = Pet::new(&AREA, &c, Rng::new(3));
    (pet.clingy, pet.sheds) = (Clingy::Off, true);
    pet.fly_somewhere(&world, None);
    pet.shed(1.0, c.scale);
    pet.grab();
    pet.release(&c);
    assert!(pet.take_events().is_empty() && pet.feather_is_loose);
    pet.fly_somewhere(&world, None);
    for _ in 0..600 {
        pet.update(STEP, &world);
    }
    assert!(pet.take_events().iter().any(|e| matches!(e, Event::Feather { .. })));
}

#[test]
fn flies_high_as_a_small_bird_on_a_tablet() {
    flies_high(800.0, 1200.0, 50, &[], 0.85);
}

#[test]
fn flies_high_as_a_small_bird_on_a_laptop() {
    flies_high(1366.0, 728.0, 50, &[], 0.67);
}

#[test]
fn flies_high_on_a_very_wide_screen() {
    flies_high(3440.0, 1400.0, 100, &[], 0.67);
}

#[test]
fn a_phone_bird_loses_feathers_but_one_that_is_off_does_not() {
    let c = green_lovebird();
    let feathers = |clingy: Clingy, sheds: bool| {
        let mut pet = Pet::new(&AREA, &c, Rng::new(5));
        (pet.clingy, pet.sheds) = (clingy, sheds);
        let mut count = 0;
        for _ in 0..432_000 {
            pet.update(STEP, &World { area: AREA, character: &c, pointer: None, pointer_busy: false, ledges: &Vec::new });
            count += pet.take_events().iter().filter(|e| matches!(e, Event::Feather { .. })).count();
        }
        count
    };
    assert_eq!(feathers(Clingy::Off, false), 0);
    let (phone, mild) = (feathers(Clingy::Off, true), feathers(Clingy::Mild, false));
    println!("{phone} feathers in two hours, {mild} with Mild");
    assert!(phone > 20 && phone < mild * 2 && mild < phone * 2);
}

#[test]
fn an_annoyed_phone_bird_loses_its_feather_high_enough_to_see_it_fall() {
    let c = sized(75);
    let phone = Area { left: 0.0, right: 360.0, top: 24.0, ground: 700.0 };
    for seed in 1..=20 {
        let mut pet = Pet::new(&phone, &c, Rng::new(seed));
        (pet.clingy, pet.sheds) = (Clingy::Off, true);
        pet.begin(Activity::Annoyed, 0.1);
        let mut feathers = Vec::new();
        for _ in 0..600 {
            pet.update(STEP, &World { area: phone, character: &c, pointer: None, pointer_busy: false, ledges: &Vec::new });
            feathers.extend(pet.take_events().into_iter().filter_map(|e| match e {
                Event::Feather { y, .. } => Some(phone.ground - y),
                _ => None,
            }));
        }
        assert!(!feathers.is_empty() && feathers[0] > 90.0, "seed {seed}: {feathers:?}");
    }
}

#[test]
fn it_brings_news_whatever_it_is_doing_and_only_then() {
    let c = green_lovebird();
    let mut sides = [0, 0];
    for clingy in Clingy::ALL {
        for (seed, start) in [
            Activity::Idle, Activity::Walk, Activity::Sleep, Activity::Preen, Activity::Sing, Activity::Play,
            Activity::Hop, Activity::Annoyed, Activity::Fly, Activity::Fall,
        ].into_iter().enumerate() {
            for on_window in [false, true] {
                let mut pet = perched(seed as u64 + 1);
                pet.clingy = clingy;
                if !on_window {
                    (pet.y, pet.perch) = (AREA.ground, None);
                }
                match start {
                    Activity::Fly => pet.fly_somewhere(&World { area: AREA, character: &c, pointer: None, pointer_busy: false, ledges: &|| vec![SHELF] }, None),
                    Activity::Fall => pet.fall((0.0, 0.0)),
                    _ => pet.begin(start, 1.5),
                }
                pet.has_news = true;
                let (mut news, mut last, mut widest) = (0, (pet.x, pet.y), None);
                while news == 0 || pet.is_fetching() {
                    assert!(pet.clock < 60.0, "{start:?}, {clingy:?}: still {:?}", pet.activity);
                    step(&mut pet, &c, STEP, &[SHELF]);
                    news += pet.take_events().iter().filter(|e| matches!(e, Event::News)).count();
                    assert!((pet.x - last.0).hypot(pet.y - last.1) < 40.0, "{start:?} jumped while {:?}", pet.activity);
                    last = (pet.x, pet.y);
                    widest = pet.pulls_note(&c).or(widest);
                }
                assert_eq!((news, pet.activity), (1, Activity::Note));
                let (edge, from_left) = widest.unwrap();
                let far_edge = if from_left { edge - PANEL_WIDTH } else { edge + PANEL_WIDTH };
                let middle = (edge + far_edge) / 2.0;
                assert!((55.0..=205.0).contains(&(middle - 500.0).abs()), "the middle of the panel is at {middle}");
                sides[(middle > 500.0) as usize] += 1;
            }
        }
    }
    assert!(sides.iter().all(|n| *n > 5), "always on the same side: {sides:?}");
}

#[test]
fn news_waits_while_the_pet_is_paused_or_held() {
    let c = green_lovebird();
    let mut pet = standing(Activity::Idle, &c);
    pet.set_paused(true);
    pet.has_news = true;
    for _ in 0..1200 {
        step(&mut pet, &c, STEP, &[]);
        assert!(!pet.is_fetching());
    }
    pet.set_paused(false);
    pet.grab();
    for _ in 0..600 {
        step(&mut pet, &c, STEP, &[]);
        assert!(pet.is_held());
    }
    pet.release(&c);
    while !pet.is_bringing_news() {
        assert!(pet.clock < 60.0, "still {:?}", pet.activity);
        step(&mut pet, &c, STEP, &[]);
    }
}

#[test]
fn news_that_is_old_by_the_time_it_gets_there_stays_outside() {
    let c = green_lovebird();
    let mut pet = standing(Activity::Idle, &c);
    pet.has_news = true;
    step(&mut pet, &c, STEP, &[]);
    assert!(pet.is_bringing_news());
    pet.has_news = false;
    settle(&mut pet, &c, &[]);
    assert!(!pet.take_events().contains(&Event::News));
}
