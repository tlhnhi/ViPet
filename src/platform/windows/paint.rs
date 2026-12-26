//! Smooth shapes and text for the settings window. GDI alone draws only jagged edges.

use super::canvas::Canvas;
use super::wide;
use crate::character::Image;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;

/// How much of a pixel, whose middle is at `x` and `y`, is inside a rectangle with round corners. 0 to 1.
fn coverage(x: f32, y: f32, r: &RECT, radius: f32) -> f32 {
    let (width, height) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
    let radius = radius.min(width / 2.0).min(height / 2.0);
    // Distance from the rectangle that the middles of the round corners make.
    let dx = (x - r.left as f32 - width / 2.0).abs() - (width / 2.0 - radius);
    let dy = (y - r.top as f32 - height / 2.0).abs() - (height / 2.0 - radius);
    let outside = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius;
    (0.5 - outside).clamp(0.0, 1.0)
}

fn mix(from: u8, to: u8, share: f32) -> u8 {
    (from as f32 + (to as f32 - from as f32) * share).round() as u8
}

/// A rectangle with round corners. With a large `radius`, it is a pill or a circle.
pub fn fill(canvas: &mut Canvas, r: RECT, radius: f32, color: COLORREF) {
    let (width, height) = (canvas.width, canvas.height);
    let [red, green, blue, _] = color.to_le_bytes();
    let pixels = canvas.pixels();
    for y in r.top.max(0)..r.bottom.min(height) {
        for x in r.left.max(0)..r.right.min(width) {
            let share = coverage(x as f32 + 0.5, y as f32 + 0.5, &r, radius);
            let pixel = &mut pixels[((y * width + x) * 4) as usize..][..3];
            for (value, to) in pixel.iter_mut().zip([blue, green, red]) {
                *value = mix(*value, to, share);
            }
        }
    }
}

/// Lays a picture over the canvas, `zoom` times as large. What is left of `edge`, or outside of the canvas, is cut off.
pub fn picture(canvas: &mut Canvas, image: &Image, zoom: f32, (left, top): (i32, i32), edge: i32) {
    let (width, height) = (canvas.width, canvas.height);
    let pixels = canvas.pixels();
    let source = |x: i32, y: i32| {
        let inside = (0..image.width as i32).contains(&x) && (0..image.height as i32).contains(&y);
        if inside { image.bgra[(y as usize * image.width + x as usize) * 4..][..4].try_into().unwrap() } else { [0u8; 4] }
    };
    let right = (left + (image.width as f32 * zoom).ceil() as i32).min(width);
    let bottom = (top + (image.height as f32 * zoom).ceil() as i32).min(height);
    for y in top.max(0)..bottom {
        for x in left.max(edge).max(0)..right {
            // Between the four nearest pixels of the picture. Without zoom, it is exactly one of them.
            let (sx, sy) = (((x - left) as f32 + 0.5) / zoom - 0.5, ((y - top) as f32 + 0.5) / zoom - 0.5);
            let (fx, fy) = (sx.floor(), sy.floor());
            let (x0, y0) = (fx as i32, fy as i32);
            let near = [source(x0, y0), source(x0 + 1, y0), source(x0, y0 + 1), source(x0 + 1, y0 + 1)];
            let from: [u8; 4] = std::array::from_fn(|i| {
                mix(mix(near[0][i], near[1][i], sx - fx), mix(near[2][i], near[3][i], sx - fx), sy - fy)
            });
            let pixel = &mut pixels[((y * width + x) * 4) as usize..][..3];
            for (value, add) in pixel.iter_mut().zip(from) {
                // The picture is already multiplied by its opacity.
                *value = (add as u32 + *value as u32 * (255 - from[3] as u32) / 255).min(255) as u8;
            }
        }
    }
}

/// `format` is one of the DT_ constants of Windows, or more.
pub fn text(canvas: &Canvas, text: &str, mut r: RECT, font: HFONT, color: COLORREF, format: DRAW_TEXT_FORMAT) {
    unsafe {
        let old = SelectObject(canvas.dc, font);
        SetBkMode(canvas.dc, TRANSPARENT as i32);
        SetTextColor(canvas.dc, color);
        DrawTextW(canvas.dc, wide(text).as_ptr(), -1, &mut r, format | DT_SINGLELINE | DT_VCENTER);
        SelectObject(canvas.dc, old);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(canvas: &mut Canvas, x: i32, y: i32) -> [u8; 3] {
        let start = ((y * canvas.width + x) * 4) as usize;
        canvas.pixels()[start..start + 3].try_into().unwrap()
    }

    #[test]
    fn shapes_have_smooth_round_corners() {
        let mut canvas = Canvas::new(20, 20).unwrap();
        let all = RECT { left: 0, top: 0, right: 20, bottom: 20 };
        fill(&mut canvas, all, 0.0, 0xFFFFFF);
        assert_eq!(at(&mut canvas, 0, 0), [255; 3], "square corners");
        fill(&mut canvas, all, 99.0, 0x563412); // COLORREF is blue, green, red.
        assert_eq!(at(&mut canvas, 0, 0), [255; 3], "outside of the circle");
        assert_eq!(at(&mut canvas, 10, 10), [0x56, 0x34, 0x12]);
        assert!((0..10).any(|x| (0x35..255).contains(&at(&mut canvas, x, 2)[1])), "no smooth edge");
    }

    #[test]
    fn a_picture_may_be_larger_than_its_place() {
        let mut canvas = Canvas::new(8, 8).unwrap();
        let image = Image { width: 20, height: 20, bgra: vec![255; 20 * 20 * 4] };
        picture(&mut canvas, &image, 1.0, (-6, -6), 3);
        assert_eq!(at(&mut canvas, 2, 4), [0; 3], "left of the edge");
        assert_eq!(at(&mut canvas, 3, 0), [255; 3]);
        assert_eq!(at(&mut canvas, 7, 7), [255; 3]);
        let mut canvas = Canvas::new(8, 8).unwrap();
        picture(&mut canvas, &image, 0.2, (0, 0), 0);
        assert_eq!((at(&mut canvas, 2, 2), at(&mut canvas, 5, 2)), ([255; 3], [0; 3]), "four pixels wide");
    }
}
