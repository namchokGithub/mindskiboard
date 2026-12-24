//! Where the user put the keyboard, apart from where it is now. A missing or
//! smaller screen can force another place; the user's own must survive that.

use crate::config::Geometry;

#[derive(Clone, Copy, Debug)]
pub struct Placement {
    wanted: Geometry,
    shown: Geometry,
}

impl Placement {
    pub const fn new(wanted: Geometry) -> Self {
        Self {
            wanted,
            shown: wanted,
        }
    }
    /// The place and size to save, and to return to when screens change.
    pub fn wanted(&self) -> Geometry {
        self.wanted
    }
    /// Reports where the window is after it was placed.
    pub fn shown(&mut self, now: Geometry) {
        self.shown = now;
    }
    /// Applies a command (collapse, new size) to the user's place. Returns the
    /// same change of `now`, so that a window on another screen does not jump.
    pub fn change(&mut self, now: Geometry, change: impl Fn(Geometry) -> Geometry) -> Geometry {
        self.wanted = change(self.wanted);
        change(now)
    }
    /// The user moved or resized the window by hand. A size that did not
    /// change may be one that a small screen forced: keep the user's.
    pub fn dragged(&mut self, now: Geometry) {
        let same = |a: f64, b: f64| (a - b).abs() < 1.0;
        self.wanted.x = now.x;
        self.wanted.y = now.y;
        if !same(now.width, self.shown.width) {
            self.wanted.width = now.width;
        }
        if !same(now.height, self.shown.height) {
            self.wanted.height = now.height;
        }
        self.shown = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAPTOP: Geometry = rect(0.0, 0.0, 1440.0, 875.0);
    const EXTERNAL: Geometry = rect(1440.0, 0.0, 2560.0, 1415.0);

    const fn rect(x: f64, y: f64, width: f64, height: f64) -> Geometry {
        Geometry {
            x,
            y,
            width,
            height,
        }
    }

    /// What the native side does: fit to the screens and report the result.
    fn show(placement: &mut Placement, target: Geometry, screens: &[Geometry]) -> Geometry {
        let shown = target.fit(screens);
        placement.shown(shown);
        shown
    }

    #[test]
    fn the_keyboard_returns_when_its_screen_comes_back() {
        let home = rect(2000.0, 900.0, 820.0, 310.0);
        let mut placement = Placement::new(home);
        assert_eq!(show(&mut placement, home, &[LAPTOP, EXTERNAL]), home);
        // Unplugged: on the laptop, but the choice is kept, also for saving.
        let there = show(&mut placement, home, &[LAPTOP]);
        assert_eq!(there.fit(&[LAPTOP]), there);
        assert_eq!(placement.wanted(), home);
        let wanted = placement.wanted();
        assert_eq!(show(&mut placement, wanted, &[LAPTOP, EXTERNAL]), home);
    }

    #[test]
    fn a_small_screen_shrinks_the_keyboard_only_while_it_is_there() {
        let home = rect(2000.0, 100.0, 2000.0, 1000.0);
        let mut placement = Placement::new(home);
        let there = show(&mut placement, home, &[LAPTOP]);
        assert_eq!((there.width, there.height), (1440.0, 875.0));
        // Moving it there is a new place, but not a wish for a smaller size.
        placement.dragged(rect(0.0, 0.0, there.width, there.height));
        assert_eq!(placement.wanted(), rect(0.0, 0.0, 2000.0, 1000.0));
        // Resizing is, for the side that was resized.
        placement.dragged(rect(10.0, 20.0, 900.0, there.height));
        assert_eq!(placement.wanted(), rect(10.0, 20.0, 900.0, 1000.0));
    }

    #[test]
    fn collapsing_on_another_screen_keeps_the_way_back() {
        let home = rect(2000.0, 900.0, 820.0, 310.0);
        let mut placement = Placement::new(home);
        let there = show(&mut placement, home, &[LAPTOP]);
        let next = placement.change(there, |g| g.collapse_bottom_left(44.0));
        // The title bar stays where it is.
        assert_eq!(next.y + next.height, there.y + there.height);
        let there = show(&mut placement, next, &[LAPTOP]);
        let next = placement.change(there, |g| g.expand_bottom_left(310.0));
        show(&mut placement, next, &[LAPTOP]);
        assert_eq!(placement.wanted(), home);
    }
}
