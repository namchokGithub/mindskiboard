//! Tray icon for Physical Keyboard Remapping on Windows: the 32x32 logo with
//! the active language code (EN/TH/KO/JA/ZH) in a corner, drawn from a tiny
//! built-in font, so no font or image library is needed. Pixels are 0xAARRGGBB
//! (BGRA in memory). `logo-32x32.bgra` is `logo-64x64.png` at half size.

pub const SIZE: usize = 32;
/// Accent background (#2563EB), opaque.
pub const BACKGROUND: u32 = 0xFF25_63EB;
pub const FOREGROUND: u32 = 0xFFFF_FFFF;
const LOGO: &[u8; SIZE * SIZE * 4] = include_bytes!("../logo-32x32.bgra");
/// Two pixels a cell: one each at the usual tray size of 16x16.
const SCALE: usize = 2;
const LETTER: usize = 3 * SCALE;
const PADDING: usize = 2;
const WIDTH: usize = 2 * LETTER + SCALE + 2 * PADDING;
const HEIGHT: usize = 5 * SCALE + 2 * PADDING;
/// The badge fills the bottom right corner.
const LEFT: usize = SIZE - WIDTH;
const TOP: usize = SIZE - HEIGHT;

fn logo_pixels() -> Vec<u32> {
    LOGO.as_chunks::<4>()
        .0
        .iter()
        .map(|bytes| u32::from_le_bytes(*bytes))
        .collect()
}

/// 3x5 glyphs, one row per entry, most significant of 3 bits = left column.
fn glyph(letter: char) -> Option<[u8; 5]> {
    Some(match letter {
        'E' => [0b111, 0b100, 0b110, 0b100, 0b111],
        'N' => [0b110, 0b101, 0b101, 0b101, 0b101],
        'T' => [0b111, 0b010, 0b010, 0b010, 0b010],
        'H' => [0b101, 0b101, 0b111, 0b101, 0b101],
        'K' => [0b101, 0b110, 0b100, 0b110, 0b101],
        'J' => [0b001, 0b001, 0b001, 0b101, 0b010],
        'A' => [0b010, 0b101, 0b111, 0b101, 0b101],
        'Z' => [0b111, 0b001, 0b010, 0b100, 0b111],
        'O' => [0b111, 0b101, 0b101, 0b101, 0b111],
        _ => return None,
    })
}

/// Pixels for a two-letter code, row-major, or `None` for other codes.
pub fn badge_pixels(code: &str) -> Option<Vec<u32>> {
    let letters: Vec<char> = code.chars().collect();
    let [first, second] = letters.as_slice() else {
        return None;
    };
    let glyphs = [glyph(*first)?, glyph(*second)?];
    let mut pixels = logo_pixels();
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            // The two free corners are cut off.
            if x + y > 0 && x + y < WIDTH + HEIGHT - 2 {
                pixels[(TOP + y) * SIZE + LEFT + x] = BACKGROUND;
            }
        }
    }
    for (index, rows) in glyphs.iter().enumerate() {
        let left = LEFT + PADDING + index * (LETTER + SCALE);
        for (y, bits) in (0..5 * SCALE).map(|y| (y, rows[y / SCALE])) {
            for x in 0..LETTER {
                if bits & (0b100 >> (x / SCALE)) != 0 {
                    pixels[(TOP + PADDING + y) * SIZE + left + x] = FOREGROUND;
                }
            }
        }
    }
    Some(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_logo_stays_visible_around_the_badge() {
        let logo = logo_pixels();
        let pixels = badge_pixels("KO").unwrap();
        assert_eq!(pixels.len(), SIZE * SIZE);
        let kept = (0..SIZE * SIZE).filter(|&i| pixels[i] == logo[i]).count();
        assert!(kept > SIZE * SIZE * 2 / 3, "{kept}");
        assert!((0..SIZE * TOP).all(|i| pixels[i] == logo[i]));
        // The logo itself is there: opaque in the middle, clear in a corner.
        assert!(logo[SIZE * SIZE / 2 + SIZE / 2] >> 24 > 0xF0);
        assert_eq!(logo[0] >> 24, 0);
    }

    #[test]
    fn badge_draws_both_letters() {
        let pixels = badge_pixels("TH").unwrap();
        let at = |x, y| pixels[y * SIZE + x];
        let (left, top) = (LEFT + PADDING, TOP + PADDING);
        // T: the top row is lit, the cell below its left end is not.
        assert_eq!(at(left, top), FOREGROUND);
        assert_eq!(at(left, top + SCALE), BACKGROUND);
        // H: the middle of its top row is unlit.
        let second = left + LETTER + SCALE;
        assert_eq!(at(second, top), FOREGROUND);
        assert_eq!(at(second + SCALE, top), BACKGROUND);
    }

    #[test]
    fn every_indicator_language_has_a_badge() {
        for code in ["EN", "TH", "KO", "JA", "ZH"] {
            assert!(badge_pixels(code).is_some(), "{code}");
        }
    }

    #[test]
    fn unknown_letters_have_no_badge() {
        assert!(badge_pixels("XX").is_none());
        assert!(badge_pixels("E").is_none());
    }
}
