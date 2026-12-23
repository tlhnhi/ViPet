//! Pictures in memory, and showing them in transparent windows.

use super::last_error;
use crate::character::{Image, Result};
use crate::scenery::Area;
use std::{mem, ptr};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// A bitmap in memory that Windows can copy to the screen with transparency.
pub struct Canvas {
    pub dc: HDC,
    pub bitmap: HBITMAP,
    previous: HGDIOBJ,
    pixels: *mut u8,
    pub width: i32,
    pub height: i32,
}

impl Canvas {
    pub fn new(width: i32, height: i32) -> Result<Self> {
        unsafe {
            let dc = CreateCompatibleDC(ptr::null_mut());
            if dc.is_null() {
                return Err(last_error("CreateCompatibleDC"));
            }
            let mut info: BITMAPINFO = mem::zeroed();
            info.bmiHeader.biSize = mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = width;
            info.bmiHeader.biHeight = -height; // Negative: first row at the top.
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut pixels = ptr::null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut pixels, ptr::null_mut(), 0);
            if bitmap.is_null() || pixels.is_null() {
                let error = last_error("CreateDIBSection");
                DeleteDC(dc);
                return Err(error);
            }
            let previous = SelectObject(dc, bitmap);
            Ok(Self { dc, bitmap, previous, pixels: pixels.cast(), width, height })
        }
    }

    pub fn from_image(image: &Image) -> Result<Self> {
        let mut canvas = Self::new(image.width as i32, image.height as i32)?;
        canvas.draw(image, false);
        Ok(canvas)
    }

    /// The pixels, four bytes each: blue, green, red, alpha.
    pub fn pixels(&mut self) -> &mut [u8] {
        // SAFETY: the bitmap holds width * height 32-bit pixels and lives as long as `self`.
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.pixels, (self.width * self.height * 4) as usize)
        }
    }

    pub fn draw(&mut self, image: &Image, mirrored: bool) {
        assert_eq!((image.width as i32, image.height as i32), (self.width, self.height));
        let target = self.pixels();
        if !mirrored {
            target.copy_from_slice(&image.bgra);
            return;
        }
        let row = image.width * 4;
        for (to, from) in target.chunks_exact_mut(row).zip(image.bgra.chunks_exact(row)) {
            for (t, f) in to.as_chunks_mut::<4>().0.iter_mut().zip(from.as_chunks::<4>().0.iter().rev()) {
                *t = *f;
            }
        }
    }

    /// Makes the empty parts catch clicks too. Windows lets clicks through where alpha is 0; 1 is still invisible.
    pub fn catch_all_clicks(&mut self) {
        for pixel in self.pixels().as_chunks_mut::<4>().0 {
            pixel[3] = pixel[3].max(1);
        }
    }

    /// How many columns of the picture at `x` are past the left and the right side of `area`.
    pub fn past_sides(&self, x: i32, area: &Area) -> (i32, i32) {
        let (left, right) = (area.left as i32 - x, x + self.width - area.right as i32);
        (left.clamp(0, self.width), right.clamp(0, self.width))
    }

    /// Shows the picture in a layered window, without the columns that `cut` leaves out on
    /// the left and the right. `opacity` is 0 to 255.
    pub fn present(&self, hwnd: HWND, x: i32, y: i32, opacity: u8, cut: (i32, i32)) -> Result<()> {
        // A window cannot be empty, so one with nothing to show becomes invisible.
        let (cut, opacity) = if cut.0 + cut.1 < self.width { (cut, opacity) } else { ((0, 0), 0) };
        let at = POINT { x: x + cut.0, y };
        let size = SIZE { cx: self.width - cut.0 - cut.1, cy: self.height };
        let origin = POINT { x: cut.0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: opacity,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let ok = unsafe {
            UpdateLayeredWindow(hwnd, ptr::null_mut(), &at, &size, self.dc, &origin, 0, &blend, ULW_ALPHA)
        };
        if ok == 0 { Err(last_error("UpdateLayeredWindow")) } else { Ok(()) }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.previous);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}
