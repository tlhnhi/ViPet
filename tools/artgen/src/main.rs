//! Draws the lovebirds from movable parts and exports PNG frames.
//!
//! Run from the project root: `cargo run --release -p artgen`
//! Frames go to `characters/<name>/<animation>/NN.png`; a contact sheet for
//! reviewing them goes to `art-preview/<name>.png`. Each character also gets
//! an `icon.ico` for the program it is built into. The README picture goes to `assets/`.

mod sounds;

use std::f32::consts::{PI, TAU};
use std::{fs, path::Path as FsPath};
use tiny_skia::*;

const CANVAS: u32 = 256;
/// Height of the ground line inside the canvas. Must match `baseline` in character.toml.
const GROUND: f32 = 240.0;

/// Width of the contact sheet, in frames.
const COLUMNS: u32 = 16;

const INK: u32 = 0x2A2430;
const WHITE: u32 = 0xFFFFFF;

/// The colors and markings that make one kind of lovebird different from another.
struct Look {
    body: u32,
    belly: u32,
    /// A bib over the upper chest, for birds that have one.
    chest: Option<u32>,
    /// The bib fades into the belly instead of ending at an edge.
    chest_fades: bool,
    wing: u32,
    wing_tip: u32,
    rump: u32,
    /// Three tail feathers, back to front.
    tail: [u32; 3],
    head: u32,
    face: u32,
    forehead: u32,
    /// Radius of the white eye ring and of the pupil.
    eye: (f32, f32),
    /// Closed eyes; must stand out against the face.
    eyelid: u32,
    beak: u32,
    beak_dark: u32,
    foot: u32,
    foot_far: u32,
}

/// Green lovebird, the peach-faced kind: green with an orange face.
const GREEN: Look = Look {
    body: 0x5DBB4B,
    belly: 0x86D368,
    chest: None,
    chest_fades: false,
    wing: 0x3C9444,
    wing_tip: 0x2B7341,
    rump: 0x3FA3DC,
    tail: [0x2B7341, 0x3FA3DC, 0x3C9444],
    head: 0x5DBB4B,
    face: 0xFFA873,
    forehead: 0xF9774F,
    eye: (10.5, 7.5),
    eyelid: INK,
    beak: 0xF26D6D,
    beak_dark: 0xCF4F57,
    foot: 0xB98A84,
    foot_far: 0x9A706C,
};

/// Blue masked lovebird: black mask, white chest and blue wings.
const BLUE_MASKED: Look = Look {
    body: 0x6DB9DB,
    belly: 0x8FD0E8,
    chest: Some(0xF7F8FA),
    chest_fades: false,
    wing: 0x2380B0,
    wing_tip: 0x1D4F70,
    rump: 0x6480D0,
    tail: [0x1D4F70, 0xA9DDEE, 0x2F93C2],
    head: 0x77747F,
    face: 0x2F2B33,
    forehead: 0x413C46,
    eye: (12.5, 7.0),
    eyelid: WHITE,
    beak: 0xF79C8E,
    beak_dark: 0xDB786F,
    foot: 0xA3A3AF,
    foot_far: 0x83838F,
};

/// Parblue euwing lovebird: yellow head and chest, light blue belly and blue wings.
const EUWING: Look = Look {
    body: 0x7CC4E4,
    belly: 0xA6DCF0,
    chest: Some(0xFFDB52),
    chest_fades: true,
    wing: 0x3E8FD0,
    wing_tip: 0x24508F,
    rump: 0x5A86DC,
    tail: [0x24508F, 0xA6DCF0, 0x3E8FD0],
    head: 0xFFD84A,
    face: 0xFFE27A,
    forehead: 0xFFAE3B,
    eye: (12.5, 7.0),
    eyelid: INK,
    beak: 0xF5793A,
    beak_dark: 0xD0562A,
    foot: 0xA3A3AF,
    foot_far: 0x83838F,
};

/// Folder name, look and voice pitch of every character this tool draws.
const CHARACTERS: [(&str, Look, f32); 3] =
    [("green-lovebird", GREEN, 1.0), ("masked-lovebird", BLUE_MASKED, 0.86), ("euwing-lovebird", EUWING, 0.86)];

#[derive(Clone, Copy)]
enum Eye {
    Open,
    Closed,
    Happy,
    Wide,
    Angry,
}

#[derive(Clone, Copy)]
enum Wings {
    /// Resting against the body, rotated by this many degrees.
    Folded(f32),
    /// Spread; -1.0 is fully down and 1.0 is fully raised.
    Spread(f32),
}

/// Things drawn around the bird. Times run from 0.0 to 1.0 over one loop.
#[derive(Clone, Copy)]
enum Extra {
    None,
    Notes(f32),
    Hearts(f32),
    Exclamation,
    /// Angry lines above the head.
    Fuming,
    /// A ball behind the bird, at this place on the canvas.
    Ball(f32, f32),
}

#[derive(Clone, Copy)]
struct Foot {
    dx: f32,
    lift: f32,
}

#[derive(Clone, Copy)]
struct Pose {
    body: (f32, f32),
    /// Degrees; negative values raise the chest.
    tilt: f32,
    puff: f32,
    head: (f32, f32),
    head_turn: f32,
    /// The head looks back over the shoulder.
    looks_back: bool,
    eye: Eye,
    beak_open: f32,
    /// Opens both halves of the beak wide, from 0.0 to 1.0. Use it instead of `beak_open`.
    gape: f32,
    wings: Wings,
    tail: f32,
    near_foot: Foot,
    far_foot: Foot,
    /// Feet hang from the body instead of standing on the ground.
    dangling: bool,
    extra: Extra,
}

const STAND: Pose = Pose {
    body: (116.0, 176.0),
    tilt: -40.0,
    puff: 1.0,
    head: (26.0, -50.0),
    head_turn: 0.0,
    looks_back: false,
    eye: Eye::Open,
    beak_open: 0.0,
    gape: 0.0,
    wings: Wings::Folded(0.0),
    tail: 0.0,
    near_foot: Foot { dx: 0.0, lift: 0.0 },
    far_foot: Foot { dx: 0.0, lift: 0.0 },
    dangling: false,
    extra: Extra::None,
};

fn paint(rgb: u32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255);
    p.anti_alias = true;
    p
}

/// A color that is solid up to `from` and gone at `to`.
fn fade(rgb: u32, from: (f32, f32), to: (f32, f32)) -> Paint<'static> {
    let (r, g, b) = ((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8);
    let stops = vec![
        GradientStop::new(0.0, Color::from_rgba8(r, g, b, 255)),
        GradientStop::new(1.0, Color::from_rgba8(r, g, b, 0)),
    ];
    let shader = LinearGradient::new(from.into(), to.into(), stops, SpreadMode::Pad, Transform::identity()).unwrap();
    Paint { shader, anti_alias: true, ..Paint::default() }
}

fn path(build: impl FnOnce(&mut PathBuilder)) -> Path {
    let mut b = PathBuilder::new();
    build(&mut b);
    b.finish().expect("path is not empty")
}

fn oval(cx: f32, cy: f32, rx: f32, ry: f32) -> Path {
    PathBuilder::from_oval(Rect::from_ltrb(cx - rx, cy - ry, cx + rx, cy + ry).unwrap()).unwrap()
}

/// A feather with its root at the origin, pointing along +x.
fn feather(len: f32, width: f32) -> Path {
    path(|b| {
        b.move_to(0.0, -width * 0.3);
        b.cubic_to(len * 0.4, -width * 0.6, len * 0.85, -width * 0.6, len, 0.0);
        b.cubic_to(len * 0.85, width * 0.5, len * 0.4, width * 0.6, 0.0, width * 0.3);
        b.close();
    })
}

struct Artist<'a> {
    look: &'a Look,
    pix: Pixmap,
    /// From frame coordinates to `pix`, so that the icon and the README picture stay sharp.
    view: Transform,
}

impl Artist<'_> {
    fn fill(&mut self, p: &Path, color: u32, t: Transform) {
        self.pix.fill_path(p, &paint(color), FillRule::Winding, t.post_concat(self.view), None);
    }

    fn fill_inside(&mut self, p: &Path, color: u32, t: Transform, clip: &Path) {
        self.paint_inside(p, &paint(color), t, clip);
    }

    fn paint_inside(&mut self, p: &Path, paint: &Paint, t: Transform, clip: &Path) {
        let t = t.post_concat(self.view);
        let mut mask = Mask::new(self.pix.width(), self.pix.height()).unwrap();
        mask.fill_path(clip, FillRule::Winding, true, t);
        self.pix.fill_path(p, paint, FillRule::Winding, t, Some(&mask));
    }

    fn line(&mut self, p: &Path, color: u32, width: f32, t: Transform) {
        let stroke = Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
        self.pix.stroke_path(p, &paint(color), &stroke, t.post_concat(self.view), None);
    }

    /// A shape with a white rim, so that it shows on any background.
    fn sticker(&mut self, p: &Path, color: u32, t: Transform) {
        self.line(p, WHITE, 5.0, t);
        self.fill(p, color, t);
    }

    fn extra(&mut self, extra: Extra) {
        // Rises from the head, growing at first and shrinking at the end.
        let floating = |t: f32, x: f32, y: f32, rise: f32| {
            let t = t.rem_euclid(1.0);
            let size = (t * PI).sin().max(0.0).sqrt().max(0.05);
            Transform::from_translate(x + 6.0 * (t * TAU).sin(), y - rise * t).pre_scale(size, size)
        };
        match extra {
            Extra::None | Extra::Ball(..) => {}
            Extra::Notes(t) => {
                let note = path(|b| {
                    b.push_oval(Rect::from_ltrb(-9.0, 4.0, 4.0, 14.0).unwrap());
                    b.move_to(0.5, 9.0);
                    b.line_to(0.5, -16.0);
                    b.quad_to(12.0, -12.0, 11.0, 0.0);
                    b.quad_to(9.0, -6.0, 4.0, -7.0);
                    b.line_to(4.0, 9.0);
                    b.close();
                });
                self.sticker(&note, 0x7A5CD6, floating(t, 198.0, 88.0, 58.0));
                self.sticker(&note, 0xE0558F, floating(t + 0.5, 230.0, 104.0, 62.0));
            }
            Extra::Hearts(t) => {
                let heart = path(|b| {
                    b.move_to(0.0, 12.0);
                    b.cubic_to(-20.0, -2.0, -11.0, -16.0, 0.0, -6.0);
                    b.cubic_to(11.0, -16.0, 20.0, -2.0, 0.0, 12.0);
                    b.close();
                });
                self.sticker(&heart, 0xF0506E, floating(t, 192.0, 72.0, 48.0));
                self.sticker(&heart, 0xFF86A0, floating(t + 0.5, 92.0, 76.0, 48.0));
            }
            Extra::Exclamation => {
                let mark = path(|b| {
                    b.move_to(-5.0, -20.0);
                    b.line_to(5.0, -20.0);
                    b.line_to(2.5, 4.0);
                    b.line_to(-2.5, 4.0);
                    b.close();
                    b.push_oval(Rect::from_ltrb(-4.0, 8.0, 4.0, 16.0).unwrap());
                });
                self.sticker(&mark, 0xF2803A, Transform::from_translate(194.0, 52.0).pre_rotate(14.0));
            }
            Extra::Fuming => {
                for angle in [-2.0, 28.0, 58.0] {
                    let t = Transform::from_translate(148.0, 122.0).pre_rotate(angle);
                    let dash = path(|b| { b.move_to(0.0, -48.0); b.line_to(0.0, -62.0); });
                    self.line(&dash, WHITE, 10.0, t);
                    self.line(&dash, 0xE5484D, 5.5, t);
                }
            }
        }
    }

    fn ball(&mut self, x: f32, y: f32) {
        // Turns as it rolls.
        let t = Transform::from_translate(x, y).pre_rotate(x * 4.4);
        let ball = oval(0.0, 0.0, 13.0, 13.0);
        self.fill(&ball, 0xF4C542, t);
        self.fill_inside(&oval(0.0, 0.0, 5.0, 16.0), 0xE5484D, t, &ball);
        self.fill(&oval(-4.0, -5.0, 3.0, 2.4), WHITE, Transform::from_translate(x, y));
    }

    fn leg(&mut self, hip: (f32, f32), foot: Foot, dangling: bool, color: u32) {
        let id = Transform::identity();
        let (x, y) = if dangling {
            (hip.0 + foot.dx, hip.1 + 24.0 - foot.lift)
        } else {
            (hip.0 + foot.dx, GROUND - 3.0 - foot.lift)
        };
        self.line(&path(|b| { b.move_to(hip.0, hip.1); b.line_to(x, y); }), color, 7.0, id);
        let droop = if dangling { 7.0 } else { 0.0 };
        self.line(&path(|b| {
            b.move_to(x - 7.0, y + droop);
            b.line_to(x, y);
            b.line_to(x + 12.0, y + droop);
        }), color, 6.0, id);
    }

    /// `raise` is -1.0 (down) to 1.0 (up). The root is in body coordinates.
    fn spread_wing(&mut self, body: Transform, root: (f32, f32), raise: f32, far: bool) {
        let (tip, cover) = (self.look.wing_tip, self.look.wing);
        // The wing looks shorter while it sweeps past the viewer.
        let reach = 0.62 + 0.38 * raise.abs();
        let lean = if far { 26.0 } else { 0.0 };
        let centre = if raise.abs() < 0.35 {
            180.0 - raise * 90.0
        } else {
            -108.0 * raise + lean * raise.signum()
        };
        let at = body.pre_translate(root.0, root.1);
        const N: usize = 7;
        for i in 0..N {
            let k = i as f32 / (N - 1) as f32;
            let side = if raise >= 0.0 { -1.0 } else { 1.0 };
            let angle = centre + side * (k * 74.0 - 22.0);
            let len = (92.0 - 40.0 * k * k) * reach;
            self.fill(&feather(len, 19.0), tip, at.pre_rotate(angle));
        }
        for i in 0..5 {
            let k = i as f32 / 4.0;
            let side = if raise >= 0.0 { -1.0 } else { 1.0 };
            let angle = centre + side * (k * 66.0 - 18.0);
            self.fill(&feather((56.0 - 16.0 * k) * reach, 24.0), cover, at.pre_rotate(angle));
        }
        self.fill(&oval(0.0, 0.0, 13.0, 12.0), cover, at);
    }

    fn head(&mut self, pose: &Pose, t: Transform) {
        let skull = oval(0.0, 0.0, 37.0, 35.0);
        // Beak first, so that the face overlaps its base.
        let jaw = path(|b| {
            b.move_to(26.0, 6.0);
            b.quad_to(42.0, 8.0, 40.0, 17.0);
            b.quad_to(32.0, 22.0, 24.0, 15.0);
            b.close();
        });
        let (mut upper_t, mut jaw_t) = (t, t.pre_concat(Transform::from_rotate_at(pose.beak_open * 24.0, 24.0, 8.0)));
        if pose.gape > 0.0 {
            let g = pose.gape;
            upper_t = t.pre_concat(Transform::from_rotate_at(-26.0 * g, 26.0, 0.0));
            // Longer than the closed jaw, which would disappear behind the face.
            jaw_t = t.pre_translate(24.0, 8.0).pre_rotate(20.0 * g).pre_scale(1.0 + 0.7 * g, 1.0 + 0.2 * g).pre_translate(-24.0, -8.0);
            let mouth = path(|b| {
                b.move_to(24.0, -6.0);
                b.line_to(38.0 + 3.0 * g, 4.0 - 6.0 * g);
                b.line_to(38.0 + 3.0 * g, 12.0 + 8.0 * g);
                b.line_to(24.0, 14.0);
                b.close();
            });
            self.fill(&mouth, 0x8E3B46, t);
        }
        self.fill(&jaw, self.look.beak_dark, jaw_t);
        self.fill(&path(|b| {
            b.move_to(26.0, -11.0);
            b.cubic_to(44.0, -14.0, 55.0, 0.0, 47.0, 21.0);
            b.cubic_to(43.0, 11.0, 36.0, 10.0, 26.0, 11.0);
            b.close();
        }), self.look.beak, upper_t);
        self.fill(&skull, self.look.head, t);
        self.fill_inside(&oval(17.0, 9.0, 29.0, 32.0), self.look.face, t, &skull);
        self.fill_inside(&oval(27.0, -22.0, 27.0, 18.0), self.look.forehead, t, &skull);

        let (ex, ey) = (11.0, -4.0);
        match pose.eye {
            Eye::Open | Eye::Wide => {
                let wide = matches!(pose.eye, Eye::Wide);
                let (ring, pupil) = if wide { (self.look.eye.0 + 2.0, 6.0) } else { self.look.eye };
                self.fill(&oval(ex, ey, ring, ring), WHITE, t);
                self.fill(&oval(ex + 1.0, ey, pupil, pupil), INK, t);
                self.fill(&oval(ex + 3.4, ey - 2.8, 2.3, 2.3), WHITE, t);
            }
            Eye::Angry => {
                let (ring, pupil) = self.look.eye;
                self.fill(&oval(ex, ey, ring, ring), WHITE, t);
                self.fill(&oval(ex + 2.5, ey + 1.5, pupil - 1.5, pupil - 1.5), INK, t);
                // A lowered lid, slanting towards the beak.
                let lid = path(|b| {
                    b.move_to(ex - 15.0, ey - 9.0);
                    b.line_to(ex + 14.0, ey);
                    b.line_to(ex + 14.0, ey - 16.0);
                    b.line_to(ex - 8.0, ey - 16.0);
                    b.close();
                });
                self.fill(&lid, self.look.face, t);
                let brow = path(|b| { b.move_to(ex - 14.0, ey - 9.0); b.line_to(ex + 13.0, ey - 0.5); });
                self.line(&brow, self.look.eyelid, 4.0, t);
            }
            Eye::Closed | Eye::Happy => {
                let bend = if matches!(pose.eye, Eye::Happy) { -9.0 } else { 8.0 };
                self.line(&path(|b| {
                    b.move_to(ex - 8.0, ey - bend * 0.3);
                    b.quad_to(ex, ey + bend, ex + 8.0, ey - bend * 0.3);
                }), self.look.eyelid, 3.6, t);
            }
        }
    }
}

fn draw(look: &Look, pose: &Pose) -> Pixmap {
    draw_on(Pixmap::new(CANVAS, CANVAS).unwrap(), Transform::identity(), look, pose)
}

fn draw_on(pix: Pixmap, view: Transform, look: &Look, pose: &Pose) -> Pixmap {
    let mut a = Artist { look, pix, view };
    let (bx, by) = pose.body;
    let body_t = Transform::from_translate(bx, by).pre_rotate(pose.tilt).pre_scale(pose.puff, pose.puff);

    if let Extra::Ball(x, y) = pose.extra {
        a.ball(x, y);
    }
    if let Wings::Spread(r) = pose.wings {
        a.spread_wing(body_t, (20.0, -16.0), r, true);
    }

    for (i, color) in look.tail.into_iter().enumerate() {
        let t = body_t.pre_translate(-34.0, 2.0).pre_rotate(180.0 + pose.tail + 11.0 - 11.0 * i as f32);
        a.fill(&feather(52.0 - 5.0 * i as f32, 19.0), color, t);
    }

    a.leg((bx + 16.0, by + 30.0), pose.far_foot, pose.dangling, look.foot_far);
    a.leg((bx - 2.0, by + 32.0), pose.near_foot, pose.dangling, look.foot);

    let torso = path(|b| {
        b.move_to(54.0, 0.0);
        b.cubic_to(54.0, 30.0, 26.0, 43.0, -4.0, 41.0);
        b.cubic_to(-32.0, 38.0, -50.0, 18.0, -52.0, 2.0);
        b.cubic_to(-48.0, -18.0, -22.0, -36.0, 8.0, -39.0);
        b.cubic_to(36.0, -40.0, 54.0, -24.0, 54.0, 0.0);
        b.close();
    });
    a.fill(&torso, look.body, body_t);
    a.fill_inside(&oval(22.0, 34.0, 52.0, 32.0), look.belly, body_t, &torso);
    if let Some(chest) = look.chest {
        if look.chest_fades {
            let bib = fade(chest, (33.0, 11.0), (13.0, 36.0));
            a.paint_inside(&oval(42.0, 10.0, 44.0, 48.0), &bib, body_t, &torso);
        } else {
            a.fill_inside(&oval(42.0, 10.0, 36.0, 44.0), chest, body_t, &torso);
        }
    }
    a.fill_inside(&oval(-46.0, -8.0, 20.0, 19.0), look.rump, body_t, &torso);

    let mut head_t = Transform::from_translate(bx + pose.head.0, by + pose.head.1);
    if pose.looks_back {
        head_t = head_t.pre_scale(-1.0, 1.0);
    }
    head_t = head_t.pre_rotate(pose.head_turn);
    if !pose.looks_back {
        a.head(pose, head_t);
    }

    match pose.wings {
        Wings::Folded(turn) => {
            let t = body_t.pre_concat(Transform::from_rotate_at(turn, 18.0, -10.0));
            let wing = path(|b| {
                b.move_to(27.0, -8.0);
                b.cubic_to(24.0, 22.0, -18.0, 28.0, -68.0, 4.0);
                b.cubic_to(-42.0, -20.0, 10.0, -40.0, 27.0, -8.0);
                b.close();
            });
            a.fill(&wing, look.wing_tip, t);
            a.fill_inside(&oval(6.0, -10.0, 42.0, 24.0), look.wing, t, &wing);
        }
        Wings::Spread(r) => a.spread_wing(body_t, (6.0, -14.0), r, false),
    }
    if pose.looks_back {
        a.head(pose, head_t); // In front of the wing it is cleaning.
    }
    a.extra(pose.extra);
    a.pix
}

fn frames(n: usize, f: impl Fn(f32) -> Pose) -> Vec<Pose> {
    (0..n).map(|i| f(i as f32 / n as f32)).collect()
}

fn animations() -> Vec<(&'static str, Vec<Pose>)> {
    // Idle frames: 0-3 breathe, 4 blinks, 5-6 tilt the head.
    let mut idle = frames(4, |t| {
        let s = (t * TAU).sin();
        Pose { puff: 1.0 + 0.012 * s, head: (26.0, -50.0 - 1.4 * s), ..STAND }
    });
    idle.push(Pose { eye: Eye::Closed, ..STAND });
    idle.push(Pose { head_turn: -9.0, head: (24.0, -51.0), ..STAND });
    idle.push(Pose { head_turn: -17.0, head: (22.0, -51.0), ..STAND });

    let walk = frames(8, |t| {
        // While a foot is down it moves back at a constant speed, so it does not slide.
        let foot = |p: f32| {
            let p = p.rem_euclid(1.0);
            if p < 0.5 {
                Foot { dx: 14.0 - 56.0 * p, lift: 0.0 }
            } else {
                let q = (p - 0.5) * 2.0;
                Foot { dx: -14.0 + 28.0 * q, lift: 11.0 * (q * PI).sin() }
            }
        };
        let bob = (t * 2.0 * TAU).cos();
        Pose {
            body: (116.0, 175.0 + 2.0 * bob),
            tilt: -36.0 + 2.5 * (t * TAU).sin(),
            head: (30.0 + 3.0 * (t * 2.0 * TAU).sin(), -48.0),
            tail: 4.0 * (t * TAU).sin(),
            near_foot: foot(t),
            far_foot: foot(t + 0.5),
            ..STAND
        }
    });

    // Runs at the mouse pointer, leaning forward with a snapping beak.
    let chase = frames(8, |t| {
        // Longer steps than in the walk; in between, both feet are off the ground.
        let foot = |p: f32| {
            let p = p.rem_euclid(1.0);
            if p < 0.35 {
                Foot { dx: 20.0 - 40.0 * p / 0.35, lift: 0.0 }
            } else {
                let q = (p - 0.35) / 0.65;
                Foot { dx: -20.0 + 40.0 * q, lift: 20.0 * (q * PI).sin() }
            }
        };
        let bob = (t * 2.0 * TAU).cos();
        Pose {
            body: (108.0, 178.0 + 3.0 * bob),
            tilt: -14.0,
            head: (47.0, -26.0 + 2.0 * bob),
            head_turn: -8.0,
            eye: Eye::Wide,
            gape: 0.75 + 0.25 * bob,
            wings: Wings::Folded(30.0 + 14.0 * bob),
            tail: 6.0 * (t * TAU).sin(),
            near_foot: foot(t),
            far_foot: foot(t + 0.5),
            ..STAND
        }
    });

    let fly = frames(8, |t| {
        let r = (t * TAU).cos();
        Pose {
            body: (118.0, 150.0 + 7.0 * r),
            tilt: -14.0,
            head: (45.0, -26.0),
            wings: Wings::Spread(r),
            near_foot: Foot { dx: -12.0, lift: 12.0 },
            far_foot: Foot { dx: -12.0, lift: 12.0 },
            dangling: true,
            ..STAND
        }
    });

    // Flies with the mouse pointer in its beak. The head stays still while the body bobs,
    // so that the beak keeps to the `grip` in character.toml.
    let carry = frames(8, |t| {
        let r = (t * TAU).cos();
        Pose {
            body: (118.0, 150.0 + 7.0 * r),
            tilt: -14.0,
            head: (45.0, -26.0 - 7.0 * r),
            eye: Eye::Happy,
            beak_open: 0.35,
            wings: Wings::Spread(r),
            near_foot: Foot { dx: -12.0, lift: 12.0 },
            far_foot: Foot { dx: -12.0, lift: 12.0 },
            dangling: true,
            ..STAND
        }
    });

    let sleep = frames(4, |t| {
        let s = (t * TAU).sin();
        Pose {
            body: (118.0, 193.0 - s),
            tilt: -24.0,
            puff: 1.07 + 0.02 * s,
            head: (27.0, -30.0 - 2.0 * s),
            head_turn: 14.0,
            eye: Eye::Closed,
            ..STAND
        }
    });

    let held = frames(4, |t| {
        let s = (t * TAU).sin();
        Pose {
            body: (116.0, 160.0),
            tilt: -58.0 + 3.0 * s,
            head: (16.0, -52.0),
            eye: Eye::Wide,
            beak_open: 0.8,
            wings: Wings::Folded(24.0 + 14.0 * s),
            near_foot: Foot { dx: 7.0 * s, lift: 0.0 },
            far_foot: Foot { dx: -7.0 * s, lift: 0.0 },
            dangling: true,
            ..STAND
        }
    });

    // The app lifts the bird off the ground; these frames only bend and stretch it.
    let hop = [(9.0, -34.0, 0.0), (-2.0, -46.0, 5.0), (-2.0, -44.0, 9.0), (4.0, -38.0, 2.0)]
        .map(|(drop, tilt, tuck)| Pose {
            body: (116.0, 176.0 + drop),
            tilt,
            wings: Wings::Folded(tuck * 1.6),
            near_foot: Foot { dx: -tuck * 0.5, lift: tuck },
            far_foot: Foot { dx: -tuck * 0.5, lift: tuck },
            ..STAND
        })
        .to_vec();

    let fall = frames(4, |t| {
        let s = (t * TAU).sin();
        Pose {
            body: (116.0, 160.0),
            tilt: -46.0 + 4.0 * s,
            head: (24.0, -48.0),
            eye: Eye::Wide,
            beak_open: 1.0,
            wings: Wings::Spread(0.75 + 0.25 * (t * TAU).cos()),
            near_foot: Foot { dx: 6.0 * s, lift: 0.0 },
            far_foot: Foot { dx: -6.0 * s, lift: 0.0 },
            dangling: true,
            ..STAND
        }
    });

    let happy = frames(6, |t| {
        let hop = (t * PI).sin();
        Pose {
            body: (116.0, 177.0 - 24.0 * hop),
            head_turn: -8.0 * (t * TAU).sin(),
            eye: Eye::Happy,
            beak_open: hop,
            wings: Wings::Folded(26.0 * (t * 2.0 * TAU).sin().abs()),
            near_foot: Foot { dx: 0.0, lift: 22.0 * hop },
            far_foot: Foot { dx: 0.0, lift: 22.0 * hop },
            extra: Extra::Hearts(t),
            ..STAND
        }
    });

    // 0 looks back, 1 bends down to the wing, 2-3 nibble at it.
    let preen = [(-46.0, 4.0, 0.0, 0.0), (-37.0, 22.0, 0.3, 4.0), (-31.0, 34.0, 0.7, 9.0), (-34.0, 38.0, 0.0, 6.0)]
        .map(|(y, turn, beak_open, wing)| Pose {
            head: (10.0, y),
            head_turn: turn,
            looks_back: true,
            eye: if turn > 30.0 { Eye::Closed } else { Eye::Open },
            beak_open,
            wings: Wings::Folded(wing),
            ..STAND
        })
        .to_vec();

    let sing = frames(8, |t| {
        let s = (t * 2.0 * TAU).sin();
        Pose {
            body: (116.0, 175.0 - 1.5 * s),
            tilt: -46.0,
            head: (20.0, -54.0 - 2.0 * s),
            head_turn: -20.0 + 4.0 * (t * TAU).sin(),
            eye: Eye::Happy,
            beak_open: 0.55 + 0.45 * s,
            tail: 5.0 * s,
            extra: Extra::Notes(t),
            ..STAND
        }
    });

    // The ball starts and ends hidden behind the bird: roll out, kick, header, roll back.
    let play = [
        (118.0, 186.0), (166.0, 226.0), (204.0, 227.0), (206.0, 227.0),
        (210.0, 190.0), (206.0, 118.0), (194.0, 66.0), (182.0, 54.0),
        (174.0, 80.0), (182.0, 44.0), (194.0, 34.0), (206.0, 62.0),
        (212.0, 130.0), (212.0, 227.0), (170.0, 226.0), (118.0, 186.0),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (x, y))| {
        let mut pose = Pose { extra: Extra::Ball(x, y), ..STAND };
        match i {
            1 | 2 | 13 | 14 => pose.head_turn = 14.0,
            3 => {
                pose.head_turn = 16.0;
                pose.near_foot = Foot { dx: -12.0, lift: 8.0 };
            }
            4 => {
                pose.tilt = -48.0;
                pose.near_foot = Foot { dx: 30.0, lift: 14.0 };
            }
            5..=7 => pose.head_turn = -18.0,
            8 => {
                pose.body.1 -= 3.0;
                pose.head.1 += 3.0;
                pose.eye = Eye::Closed;
            }
            9..=11 => {
                pose.head_turn = -16.0;
                pose.eye = Eye::Happy;
                pose.beak_open = 0.6;
                pose.wings = Wings::Folded(if i == 10 { 24.0 } else { 10.0 });
            }
            _ => {}
        }
        pose
    })
    .collect();

    let surprised = [(6.0, 0.0), (0.0, 26.0), (0.0, 22.0), (5.0, 0.0)]
        .map(|(drop, lift)| Pose {
            body: (116.0, 176.0 + drop - lift),
            eye: Eye::Wide,
            beak_open: 0.9,
            wings: if lift > 0.0 { Wings::Folded(30.0) } else { Wings::Folded(8.0) },
            near_foot: Foot { dx: 6.0, lift },
            far_foot: Foot { dx: -4.0, lift },
            extra: Extra::Exclamation,
            ..STAND
        })
        .to_vec();

    let annoyed = frames(6, |t| {
        let s = (t * 2.0 * TAU).sin();
        Pose {
            body: (116.0 + 2.5 * s, 178.0),
            tilt: -30.0,
            puff: 1.1,
            head: (34.0, -44.0 + 2.0 * s),
            head_turn: 6.0,
            eye: Eye::Angry,
            beak_open: if t < 0.5 { 1.0 } else { 0.2 },
            wings: Wings::Folded(18.0 + 12.0 * s),
            tail: 10.0 * s,
            near_foot: Foot { dx: 0.0, lift: if (0.5..0.8).contains(&t) { 9.0 } else { 0.0 } },
            extra: Extra::Fuming,
            ..STAND
        }
    });

    // Watches something above it; the second frame blinks.
    let look_up = [Eye::Open, Eye::Closed]
        .map(|eye| Pose { tilt: -48.0, head: (18.0, -52.0), head_turn: -30.0, eye, ..STAND })
        .to_vec();

    vec![("idle", idle), ("walk", walk), ("chase", chase), ("hop", hop), ("fly", fly), ("carry", carry), ("fall", fall),
        ("sleep", sleep), ("held", held), ("happy", happy),
        ("preen", preen), ("sing", sing), ("play", play), ("surprised", surprised), ("annoyed", annoyed),
        ("look_up", look_up)]
}

fn main() {
    for (character, look, pitch) in &CHARACTERS {
        export(character, look);
        export_props(character, look);
        export_icon(character, look);
        sounds::export(&FsPath::new("characters").join(character).join("sounds"), *pitch);
    }
    fs::create_dir_all("assets").unwrap();
    export_banner();
}

fn rounded_card(width: f32, height: f32, radius: f32) -> Path {
    let (w, h, r) = (width, height, radius);
    path(|b| {
        b.move_to(r, 0.0);
        b.line_to(w - r, 0.0);
        b.quad_to(w, 0.0, w, r);
        b.line_to(w, h - r);
        b.quad_to(w, h, w - r, h);
        b.line_to(r, h);
        b.quad_to(0.0, h, 0.0, h - r);
        b.line_to(0.0, r);
        b.quad_to(0.0, 0.0, r, 0.0);
        b.close();
    })
}

const SKY: u32 = 0xCFEAF7;

/// The bird's head on a sky-blue tile, in every size that Windows asks for.
fn export_icon(character: &str, look: &Look) {
    let pictures: Vec<(u32, Vec<u8>)> = [16, 20, 24, 32, 40, 48, 64, 128, 256]
        .into_iter()
        .map(|size| {
            let side = size as f32;
            let tile = rounded_card(side, side, side * 0.22);
            let mut pix = Pixmap::new(size, size).unwrap();
            pix.fill_path(&tile, &paint(SKY), FillRule::Winding, Transform::identity(), None);
            // The part of the standing frame that shows: the head and the shoulders.
            let (left, top, shown) = (91.0, 78.0, 112.0);
            let zoom = side / shown;
            let view = Transform::from_scale(zoom, zoom).pre_translate(-left, -top);
            let mut pix = draw_on(pix, view, look, &STAND);
            let mut mask = Mask::new(size, size).unwrap();
            mask.fill_path(&tile, FillRule::Winding, true, Transform::identity());
            pix.apply_mask(&mask);
            (size, pix.encode_png().unwrap())
        })
        .collect();

    let mut ico: Vec<u8> = Vec::new();
    for word in [0u16, 1, pictures.len() as u16] {
        ico.extend(word.to_le_bytes());
    }
    let mut offset = 6 + 16 * pictures.len() as u32;
    for (size, png) in &pictures {
        let side = *size as u8; // 256 is stored as 0, as the format asks.
        ico.extend([side, side, 0, 0, 1, 0, 32, 0]);
        ico.extend((png.len() as u32).to_le_bytes());
        ico.extend(offset.to_le_bytes());
        offset += png.len() as u32;
    }
    for (_, png) in &pictures {
        ico.extend(png);
    }
    fs::write(FsPath::new("characters").join(character).join("icon.ico"), ico).unwrap();
}

/// The picture at the top of the README.
fn export_banner() {
    let anims = animations();
    let cast = [
        ("walk", 1),
        ("sing", 1),
        ("play", 9),
        ("happy", 2),
        ("sleep", 0),
    ];
    let (width, height) = (1200, 280);
    let mut pix = Pixmap::new(width, height).unwrap();
    let card = rounded_card(width as f32, height as f32, 28.0);
    pix.fill_path(&card, &paint(SKY), FillRule::Winding, Transform::identity(), None);
    for (i, (name, frame)) in cast.into_iter().enumerate() {
        let (_, poses) = anims.iter().find(|(n, _)| *n == name).unwrap();
        let view = Transform::from_translate(i as f32 * 232.0 + 4.0, 8.0);
        pix = draw_on(pix, view, &BLUE_MASKED, &poses[frame]);
    }
    pix.save_png("assets/banner.png").unwrap();
}

/// The things a bird leaves behind.
fn export_props(character: &str, look: &Look) {
    let folder = FsPath::new("characters").join(character).join("props");
    fs::create_dir_all(&folder).unwrap();

    let mut plume = Artist { look, pix: Pixmap::new(60, 32).unwrap(), view: Transform::identity() };
    let t = Transform::from_translate(10.0, 20.0).pre_rotate(-10.0);
    plume.line(&feather(44.0, 17.0), WHITE, 3.0, t);
    plume.fill(&feather(44.0, 17.0), look.wing, t);
    plume.line(&path(|b| { b.move_to(-6.0, 0.0); b.line_to(36.0, 0.0); }), look.tail[1], 2.2, t);
    plume.pix.save_png(folder.join("feather.png")).unwrap();
}

fn export(character: &str, look: &Look) {
    let out = FsPath::new("characters").join(character);
    assert!(out.join("character.toml").is_file(), "run this from the ViPet project root");
    let anims = animations();
    let mut sheet = Pixmap::new(CANVAS * COLUMNS, CANVAS * anims.len() as u32).unwrap();
    sheet.fill(Color::from_rgba8(236, 238, 242, 255));
    for (row, (name, poses)) in anims.iter().enumerate() {
        fs::create_dir_all(out.join(name)).unwrap();
        for (i, pose) in poses.iter().enumerate() {
            let pix = draw(look, pose);
            pix.save_png(out.join(name).join(format!("{i:02}.png"))).unwrap();
            sheet.draw_pixmap((i as u32 * CANVAS) as i32, (row as u32 * CANVAS) as i32,
                pix.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        }
        println!("{character}/{name}: {} frames", poses.len());
    }
    fs::create_dir_all("art-preview").unwrap();
    let mut small = Pixmap::new(120 * COLUMNS, 120 * anims.len() as u32).unwrap();
    let k = 120.0 / CANVAS as f32;
    let smooth = PixmapPaint { quality: FilterQuality::Bilinear, ..PixmapPaint::default() };
    small.draw_pixmap(0, 0, sheet.as_ref(), &smooth, Transform::from_scale(k, k), None);
    small.save_png(format!("art-preview/{character}.png")).unwrap();
}
