//! Works out where the pet can stand. Pure geometry, so it can be tested and ported.

/// The usable part of one monitor, in screen pixels.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Area {
    pub left: f32,
    pub right: f32,
    pub top: f32,
    /// The top of a bottom taskbar, or the bottom of the screen.
    pub ground: f32,
}

/// An app window, as seen on the screen.
#[derive(Clone, Copy, Debug)]
pub struct Window {
    pub id: isize,
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    /// False for menus and similar windows, which only hide what is behind them.
    pub can_perch: bool,
    /// Has no title bar, as in fullscreen video and games.
    pub borderless: bool,
    pub always_on_top: bool,
}

/// Whether the app in use on this monitor fills the whole screen.
/// `windows` must be ordered front to back; `monitor` includes the taskbar.
pub fn is_fullscreen(windows: &[Window], monitor: &Area) -> bool {
    let fills = |w: &Window| {
        w.borderless
            && w.left <= monitor.left
            && w.right >= monitor.right
            && w.top <= monitor.top
            && w.bottom >= monitor.ground
    };
    let is_here = |w: &Window| {
        let (x, y) = ((w.left + w.right) / 2.0, (w.top + w.bottom) / 2.0);
        (monitor.left..monitor.right).contains(&x) && (monitor.top..monitor.ground).contains(&y)
    };
    windows
        .iter()
        .filter(|w| w.can_perch && is_here(w))
        // Small windows that float above everything do not end a movie.
        .find(|w| fills(w) || !w.always_on_top)
        .is_some_and(fills)
}

/// A visible stretch of a window's top edge.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Ledge {
    pub window: isize,
    /// Left edge of the whole window; tells a moved window from a partly covered one.
    pub origin: f32,
    pub left: f32,
    pub right: f32,
    pub y: f32,
}

/// Finds the visible top edges. `windows` must be ordered front to back.
pub fn visible_ledges(windows: &[Window]) -> Vec<Ledge> {
    let mut ledges = Vec::new();
    for (i, w) in windows.iter().enumerate().filter(|(_, w)| w.can_perch) {
        let mut open = vec![(w.left, w.right)];
        for cover in windows[..i].iter().filter(|c| c.top <= w.top && w.top < c.bottom) {
            open = open
                .into_iter()
                .flat_map(|(l, r)| [(l, r.min(cover.left)), (l.max(cover.right), r)])
                .filter(|(l, r)| l < r)
                .collect();
        }
        ledges.extend(open.into_iter().map(|(left, right)| Ledge {
            window: w.id,
            origin: w.left,
            left,
            right,
            y: w.top,
        }));
    }
    ledges
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(id: isize, left: f32, top: f32, right: f32, bottom: f32) -> Window {
        Window { id, left, top, right, bottom, can_perch: true, borderless: false, always_on_top: false }
    }

    fn spans(windows: &[Window], id: isize) -> Vec<(f32, f32)> {
        visible_ledges(windows).iter().filter(|l| l.window == id).map(|l| (l.left, l.right)).collect()
    }

    #[test]
    fn a_window_in_front_splits_the_edge_behind_it() {
        let windows = [window(1, 300.0, 50.0, 500.0, 400.0), window(2, 100.0, 200.0, 900.0, 600.0)];
        assert_eq!(spans(&windows, 1), [(300.0, 500.0)]);
        assert_eq!(spans(&windows, 2), [(100.0, 300.0), (500.0, 900.0)]);
    }

    #[test]
    fn a_fully_covered_edge_is_not_a_ledge() {
        let windows = [window(1, 0.0, 0.0, 1000.0, 800.0), window(2, 100.0, 200.0, 900.0, 600.0)];
        assert!(spans(&windows, 2).is_empty());
    }

    #[test]
    fn windows_below_the_edge_do_not_cover_it() {
        let windows = [window(1, 0.0, 300.0, 1000.0, 800.0), window(2, 100.0, 200.0, 900.0, 600.0)];
        assert_eq!(spans(&windows, 2), [(100.0, 900.0)]);
    }

    #[test]
    fn menus_cover_edges_but_are_not_ledges() {
        let mut menu = window(1, 300.0, 50.0, 500.0, 400.0);
        menu.can_perch = false;
        let windows = [menu, window(2, 100.0, 200.0, 900.0, 600.0)];
        assert!(spans(&windows, 1).is_empty());
        assert_eq!(spans(&windows, 2).len(), 2);
    }

    #[test]
    fn fullscreen_means_the_front_app_fills_its_monitor() {
        let monitor = Area { left: 0.0, right: 1000.0, top: 0.0, ground: 800.0 };
        let movie = Window { borderless: true, ..window(1, 0.0, 0.0, 1000.0, 800.0) };
        let app = window(2, 100.0, 100.0, 600.0, 500.0);
        let floating = Window { always_on_top: true, ..app };
        let maximized = window(3, 0.0, 0.0, 1000.0, 800.0); // With a hidden taskbar.
        let elsewhere = window(4, 1100.0, 100.0, 1600.0, 500.0);
        assert!(is_fullscreen(&[movie], &monitor));
        assert!(is_fullscreen(&[floating, movie], &monitor));
        assert!(is_fullscreen(&[elsewhere, movie], &monitor));
        assert!(!is_fullscreen(&[app, movie], &monitor));
        assert!(!is_fullscreen(&[maximized], &monitor));
        assert!(!is_fullscreen(&[], &monitor));
        let next_door = Area { left: 1000.0, right: 2000.0, ..monitor };
        assert!(!is_fullscreen(&[movie], &next_door));
    }
}
