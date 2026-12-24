//! Key effects that leave the key: a ring, a glow or particles for each press.

use crate::Burst;
use slint::Model;
use std::rc::Rc;

/// Presses shown at once. A later one takes the place of the oldest.
const SLOTS: usize = 12;

#[derive(Default)]
pub(super) struct Bursts {
    pub(super) rows: Rc<slint::VecModel<Burst>>,
    next: usize,
}

impl Bursts {
    /// Without effects there are no rows, so that nothing is created for them.
    pub(super) fn set_on(&mut self, on: bool) {
        if on != (self.rows.row_count() > 0) {
            let rows = if on { SLOTS } else { 0 };
            self.rows.set_vec(vec![Burst::default(); rows]);
            self.next = 0;
        }
    }

    /// Starts the effect on a key, given its place on the board.
    pub(super) fn add(&mut self, x: f32, y: f32, w: f32, h: f32) {
        let Some(old) = self.rows.row_data(self.next) else {
            return;
        };
        let shot = old.shot + 1;
        self.rows
            .set_row_data(self.next, Burst { x, y, w, h, shot });
        self.next = (self.next + 1) % SLOTS;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_oldest_press_makes_room_for_the_next() {
        let mut bursts = Bursts::default();
        bursts.set_on(true);
        for x in 0..=SLOTS {
            bursts.add(x as f32, 0.0, 1.0, 1.0);
        }
        let shown: Vec<_> = bursts.rows.iter().map(|row| (row.x, row.shot)).collect();
        assert_eq!(shown.len(), SLOTS);
        assert_eq!(shown[0], (SLOTS as f32, 2));
        assert_eq!(shown[1], (1.0, 1));
    }

    #[test]
    fn no_rows_without_an_effect() {
        let mut bursts = Bursts::default();
        bursts.add(1.0, 1.0, 1.0, 1.0);
        assert_eq!(bursts.rows.row_count(), 0);
        bursts.set_on(true);
        bursts.set_on(false);
        assert_eq!(bursts.rows.row_count(), 0);
    }
}
