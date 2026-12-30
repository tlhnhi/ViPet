//! Draws the note with news about Claude: a panel of light, where the pet's own notes are paper.

use super::canvas::Canvas;
use super::{paint, wide};
use crate::behavior::PANEL_WIDTH;
use crate::character::Result;
use vipet_core::claude::{News, Reason};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;

// Pixels at 100% display scaling, from the top left corner of the panel.
/// With one line for the project and one below it. Every further line makes the panel higher.
const HEIGHT: f32 = 104.0;
const PROJECT_LINE: f32 = 22.0;
const DETAIL_LINE: f32 = 16.0;
/// More lines than this would cover too much of the screen.
const MOST_LINES: usize = 6;
/// Room for a line of text.
const LINE_WIDTH: f32 = 166.0;
/// Room for the glow, on every side of the panel.
const GLOW: f32 = 8.0;
const CORNERS: [(f32, f32); 6] = [(15.0, 3.0), (197.0, 3.0), (197.0, 89.0), (185.0, 101.0), (3.0, 101.0), (3.0, 15.0)];
/// Thick lines around the two corners that are cut off.
const BRACKETS: [[(f32, f32); 4]; 2] =
    [[(197.0, 72.0), (197.0, 89.0), (185.0, 101.0), (168.0, 101.0)], [(3.0, 32.0), (3.0, 15.0), (15.0, 3.0), (32.0, 3.0)]];
const TICK: [(f32, f32); 3] = [(21.66, 22.26), (24.73, 25.33), (30.43, 18.75)];
const ICON: (f32, f32) = (26.0, 22.0);

/// Red, green and blue.
type Color = [u8; 3];
const WHITE: Color = [255; 3];

struct Colors {
    line: Color,
    fill: Color,
    ink: Color,
    tag: Color,
    glow: Option<Color>,
}

const BLUE: Colors = Colors {
    line: [0x12, 0x68, 0x9A],
    fill: [0xD3, 0xF1, 0xFC],
    ink: [0x0B, 0x35, 0x50],
    tag: [0x0B, 0x56, 0x80],
    glow: Some([0x4C, 0xC9, 0xF5]),
};
const AMBER: Colors = Colors {
    line: [0xA8, 0x5F, 0x00],
    fill: [0xFF, 0xEF, 0xC9],
    ink: [0x4A, 0x2A, 0x00],
    tag: [0x7A, 0x43, 0x00],
    glow: Some([0xFF, 0xB9, 0x38]),
};
/// The panel flashes in these. Its text stays readable.
const BLUE_FLASH: Colors = Colors { fill: [0x4C, 0xC9, 0xF5], tag: BLUE.ink, ..BLUE };
const AMBER_FLASH: Colors = Colors { fill: [0xFF, 0xB9, 0x38], tag: AMBER.ink, ..AMBER };
const UNLIT: Colors = Colors {
    line: [0x5F, 0x7F, 0x92],
    fill: [0xDC, 0xE7, 0xEC],
    ink: [0x2C, 0x47, 0x57],
    tag: [0x3F, 0x5D, 0x6E],
    glow: None,
};

/// The same panel in three lights, and how many pixels its glow takes on each side.
pub struct Panel {
    pub unlit: Canvas,
    pub lit: Canvas,
    pub flash: Canvas,
    pub glow: i32,
}

impl Panel {
    pub fn new(news: &News, scale: f32) -> Result<Self> {
        let (lit, flash) = if news.reason == Reason::Done { (BLUE, BLUE_FLASH) } else { (AMBER, AMBER_FLASH) };
        let lines = Lines::new(news, scale)?;
        Ok(Self {
            unlit: draw(news, &lines, &UNLIT, scale)?,
            lit: draw(news, &lines, &lit, scale)?,
            flash: draw(news, &lines, &flash, scale)?,
            glow: (GLOW * scale).round() as i32,
        })
    }
}

/// The text below the tag, broken so that names are shown in full.
struct Lines {
    project: Vec<String>,
    detail: Vec<String>,
}

impl Lines {
    fn new(news: &News, scale: f32) -> Result<Self> {
        let canvas = Canvas::new(1, 1)?; // Only to measure text.
        let room = (LINE_WIDTH * scale).round() as i32;
        let broken = |text: &str, font: HFONT| {
            let lines = wrap(text, |part| width_of(&canvas, part, font) <= room);
            unsafe { DeleteObject(font) };
            lines
        };
        Ok(Self { project: broken(news.project(), large_font(scale)), detail: broken(&news.detail(), small_font(scale)) })
    }

    /// How much higher than usual the panel is, at 100% display scaling.
    fn extra_height(&self) -> f32 {
        (self.project.len() - 1) as f32 * PROJECT_LINE + (self.detail.len() - 1) as f32 * DETAIL_LINE
    }
}

fn large_font(scale: f32) -> HFONT {
    font((18.0 * scale).round() as i32, FW_BOLD)
}

fn small_font(scale: f32) -> HFONT {
    font((13.0 * scale).round() as i32, FW_NORMAL)
}

/// Moves the lower half of a shape down.
fn stretch<const N: usize>(shape: [(f32, f32); N], extra: f32) -> [(f32, f32); N] {
    shape.map(|(x, y)| (x, if y > HEIGHT / 2.0 { y + extra } else { y }))
}

fn distance_to_line((x, y): (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let along = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    (x - a.0 - dx * along).hypot(y - a.1 - dy * along)
}

fn distance_to_path(at: (f32, f32), path: &[(f32, f32)]) -> f32 {
    path.windows(2).map(|p| distance_to_line(at, p[0], p[1])).fold(f32::INFINITY, f32::min)
}

/// Negative inside of the panel. Its corners are in clockwise order.
fn distance_to_panel(at: (f32, f32), corners: [(f32, f32); 6]) -> f32 {
    let sides = || corners.into_iter().zip(corners.into_iter().cycle().skip(1));
    let distance = sides().map(|(a, b)| distance_to_line(at, a, b)).fold(f32::INFINITY, f32::min);
    let inside = sides().all(|(a, b)| (b.0 - a.0) * (at.1 - a.1) - (b.1 - a.1) * (at.0 - a.0) >= 0.0);
    if inside { -distance } else { distance }
}

fn draw(news: &News, lines: &Lines, colors: &Colors, scale: f32) -> Result<Canvas> {
    let px = |v: f32| (v * scale).round() as i32;
    let margin = px(GLOW);
    let extra = lines.extra_height();
    let (corners, brackets) = (stretch(CORNERS, extra), BRACKETS.map(|path| stretch(path, extra)));
    let (width, height) = (px(PANEL_WIDTH) + 2 * margin, px(HEIGHT + extra) + 2 * margin);
    let mut canvas = Canvas::new(width, height)?;

    let mut opacities = Vec::with_capacity((width * height) as usize);
    for (i, pixel) in canvas.pixels().as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (i as i32 % width - margin, i as i32 / width - margin);
        let at = ((x as f32 + 0.5) / scale, (y as f32 + 0.5) / scale);
        // How much of the pixel is within this distance of a line, with smooth edges.
        let within = |distance: f32, reach: f32| ((reach - distance) * scale + 0.5).clamp(0.0, 1.0);
        let edge = distance_to_panel(at, corners);
        let bracket = brackets.iter().map(|path| distance_to_path(at, path)).fold(f32::INFINITY, f32::min);
        let icon = (at.0 - ICON.0).hypot(at.1 - ICON.1);
        let tick = if news.reason == Reason::Done { distance_to_path(at, &TICK) } else { f32::INFINITY };
        let glow = colors.glow.map_or(0.0, |_| 0.8 * (1.0 - (edge - 3.0) / GLOW).clamp(0.0, 1.0).powi(2));
        let layers = [
            (colors.glow.unwrap_or(WHITE), glow),
            (WHITE, within(edge, 3.0)),
            (colors.fill, within(edge, 0.0)),
            (colors.line, within(edge.abs(), 1.25)),
            (colors.line, within(bracket, 2.5)),
            (colors.line, within(icon, 9.0)),
            (WHITE, within(tick, 0.9)),
        ];
        // Multiplied by their opacity, as Windows wants them.
        let (mut mixed, mut opacity) = ([0.0f32; 3], 0.0f32);
        for (color, share) in layers {
            for (value, add) in mixed.iter_mut().zip(color) {
                *value += (add as f32 - *value) * share;
            }
            opacity += (1.0 - opacity) * share;
        }
        let [red, green, blue] = mixed.map(|v| v.round() as u8);
        *pixel = [blue, green, red, (opacity * 255.0).round() as u8];
        opacities.push(pixel[3]);
    }

    let place = |left: f32, top: f32, right: f32, bottom: f32| {
        RECT { left: px(left) + margin, top: px(top) + margin, right: px(right) + margin, bottom: px(bottom) + margin }
    };
    let (small, bold, large) = (small_font(scale), font(px(13.0), FW_BOLD), large_font(scale));
    let ink = to_colorref(colors.ink);
    let tag = news.tag();
    let tag_end = 42.0 + width_of(&canvas, &tag, bold) as f32 / scale;
    paint::text(&canvas, &tag, place(42.0, 12.0, 183.0, 32.0), bold, to_colorref(colors.tag), DT_NOPREFIX);
    if news.reason == Reason::Waiting {
        let icon = place(ICON.0 - 9.0, ICON.1 - 9.0, ICON.0 + 9.0, ICON.1 + 9.0);
        paint::text(&canvas, "?", icon, bold, 0xFFFFFF, DT_CENTER | DT_NOPREFIX);
    }
    let mut top = 41.0;
    for line in &lines.project {
        paint::text(&canvas, line, place(17.0, top, 187.0, top + 23.0), large, ink, DT_NOPREFIX);
        top += PROJECT_LINE;
    }
    top += 10.0;
    for line in &lines.detail {
        paint::text(&canvas, line, place(17.0, top, 187.0, top + 19.0), small, ink, DT_NOPREFIX);
        top += DETAIL_LINE;
    }
    for font in [small, bold, large] {
        unsafe { DeleteObject(font) };
    }
    let line = to_colorref(colors.line);
    let middle = place(tag_end + 7.0, ICON.1, 162.0, ICON.1);
    paint::fill(&mut canvas, RECT { bottom: middle.top + px(1.0).max(1), ..middle }, 0.0, line);
    paint::fill(&mut canvas, place(169.0, 20.0, 183.0, 24.0), 0.0, line);

    // Text drawing leaves the alpha bytes at zero.
    for (pixel, opacity) in canvas.pixels().as_chunks_mut::<4>().0.iter_mut().zip(opacities) {
        pixel[3] = opacity;
    }
    Ok(canvas)
}

fn to_colorref([red, green, blue]: Color) -> COLORREF {
    u32::from_le_bytes([red, green, blue, 0])
}

/// Windows picks a similar font when this one is missing.
fn font(pixels: i32, weight: u32) -> HFONT {
    unsafe {
        CreateFontW(
            -pixels, 0, 0, 0, weight as i32, 0, 0, 0,
            DEFAULT_CHARSET as u32, OUT_DEFAULT_PRECIS as u32, CLIP_DEFAULT_PRECIS as u32,
            ANTIALIASED_QUALITY as u32, FIXED_PITCH as u32, wide("Consolas").as_ptr(),
        )
    }
}

fn width_of(canvas: &Canvas, text: &str, font: HFONT) -> i32 {
    let text: Vec<u16> = text.encode_utf16().collect();
    let mut size = SIZE { cx: 0, cy: 0 };
    unsafe {
        let old = SelectObject(canvas.dc, font);
        GetTextExtentPoint32W(canvas.dc, text.as_ptr(), text.len() as i32, &mut size);
        SelectObject(canvas.dc, old);
    }
    size.cx
}

/// Breaks a text into lines that fit, after a space or a sign between words if there is one.
/// Only what is too long for `MOST_LINES` loses a part.
fn wrap(text: &str, fits: impl Fn(&str) -> bool) -> Vec<String> {
    let mut lines = Vec::new();
    let mut rest = text;
    while !rest.is_empty() && !fits(rest) && lines.len() + 1 < MOST_LINES {
        let ends = || rest.char_indices().map(|(at, c)| (at + c.len_utf8(), c));
        // Not even one letter fits: it still goes on.
        let most = ends().map(|(end, _)| end).take_while(|end| fits(rest[..*end].trim_end())).last();
        let most = most.unwrap_or_else(|| ends().next().map_or(rest.len(), |(end, _)| end));
        let between_words = ends().take_while(|(end, _)| *end <= most).filter(|(_, c)| " -_.".contains(*c)).last();
        // A break near the start would waste the line.
        let end = between_words.map(|(end, _)| end).filter(|end| end * 3 > most).unwrap_or(most);
        lines.push(rest[..end].trim_end().into());
        rest = rest[end..].trim_start();
    }
    if !rest.is_empty() || lines.is_empty() {
        lines.push(shorten(rest, fits));
    }
    lines
}

/// Leaves out the middle of a name that is too long, because often only the ends tell names apart.
fn shorten(name: &str, fits: impl Fn(&str) -> bool) -> String {
    if fits(name) {
        return name.into();
    }
    let letters: Vec<char> = name.chars().collect();
    (1..letters.len())
        .rev()
        .map(|kept| {
            let (start, end) = letters.split_at(kept.div_ceil(2));
            start.iter().chain(&['…']).chain(&end[end.len() - kept / 2..]).collect::<String>()
        })
        .find(|short| fits(short))
        .unwrap_or_else(|| "…".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use vipet_core::claude::{Session, Watch};

    fn news(status: &str, names: &[&str]) -> News {
        let mut watch = Watch::default();
        for (seconds, status) in [(0, "busy"), (300, "busy"), (20, status)] {
            for _ in 0..=seconds / 5 {
                let session = |name| Session::read(&format!(r#"{{"status":"{status}","cwd":"C:/{name}"}}"#));
                watch.look((1..).zip(names.iter().map(session)).collect(), 5.0, 0.0);
            }
        }
        watch.news().unwrap()
    }

    #[test]
    fn long_names_lose_their_middle() {
        let fits = |text: &str| text.chars().count() <= 9;
        assert_eq!(shorten("short", fits), "short");
        assert_eq!(shorten("customer-portal", fits), "cust…rtal");
        assert_eq!(shorten("ééééééééééé", fits), "éééé…éééé");
        assert_eq!(shorten("ab", |_| false), "…");
    }

    #[test]
    fn long_names_go_on_in_the_next_line() {
        let fits = |text: &str| text.chars().count() <= 9;
        assert_eq!(wrap("short", fits), ["short"]);
        assert_eq!(wrap("customer-portal-app", fits), ["customer-", "portal-", "app"]);
        assert_eq!(wrap("customerportal", fits), ["customerp", "ortal"]);
        assert_eq!(wrap("a-customerportal", fits), ["a-custome", "rportal"]);
        assert_eq!(wrap("+ one, two, three", fits), ["+ one,", "two,", "three"]);
        assert_eq!(wrap("éééééééééé", fits), ["ééééééééé", "é"]);
        assert_eq!(wrap("", fits), [""]);
        let endless = wrap(&"x".repeat(100), fits);
        assert_eq!((endless.len(), endless[5].as_str()), (MOST_LINES, "xxxx…xxxx"));
        assert_eq!(wrap("abc", |_| false), ["a", "b", "c"]); // Nothing fits, and it still ends.
    }

    #[test]
    fn a_panel_grows_until_every_name_is_in_it() {
        let lines = |names: &[&str]| Lines::new(&news("idle", names), 1.5).unwrap();
        let short = lines(&["ViPet"]);
        assert_eq!((short.project.len(), short.extra_height()), (1, 0.0));
        let long = lines(&["customer-portal-backend-integration-tests"]);
        assert_eq!(long.project.concat(), "customer-portal-backend-integration-tests");
        assert!(long.extra_height() >= PROJECT_LINE);
        let many = lines(&["one", "customer-portal", "customer-backend", "documentation-website"]);
        let all = [many.project.join(" "), many.detail.join(" ")].concat();
        for name in ["one", "customer-portal", "customer-backend", "documentation-website"] {
            assert!(all.contains(name), "{name} is missing in {all}");
        }
    }

    #[test]
    fn a_panel_is_solid_with_cut_corners_and_glows_when_lit() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            for (status, names) in [("idle", vec!["ViPet"]), ("waiting", vec!["a", "b", "c"]), ("idle", vec!["漢字漢字漢字漢字漢字漢字漢字漢字"])] {
                let panel = Panel::new(&news(status, &names), scale).unwrap();
                let Panel { mut unlit, mut lit, flash, glow } = panel;
                assert_eq!((flash.width, flash.height), (lit.width, lit.height));
                let opacity = |canvas: &mut Canvas, x: f32, y: f32| {
                    let (x, y) = ((x * scale) as i32 + glow, (y * scale) as i32 + glow);
                    let i = ((y * canvas.width + x) * 4 + 3) as usize;
                    canvas.pixels()[i]
                };
                assert_eq!(lit.width, (200.0 * scale) as i32 + 2 * glow);
                for (x, y) in [(100.0, 52.0), (20.0, 50.0), (26.0, 22.0), (175.0, 22.0), (60.0, 82.0)] {
                    assert_eq!((opacity(&mut lit, x, y), opacity(&mut unlit, x, y)), (255, 255), "{x}, {y}");
                }
                assert_eq!(opacity(&mut unlit, 1.0, 1.0), 0, "cut off");
                assert_eq!(opacity(&mut unlit, 100.0, -4.0), 0);
                assert!((1..200).contains(&opacity(&mut lit, 100.0, -4.0)), "no glow");
                for pixel in lit.pixels().as_chunks::<4>().0 {
                    assert!(pixel[..3].iter().all(|v| *v <= pixel[3]), "brighter than its opacity: {pixel:?}");
                }
            }
        }
    }
}
