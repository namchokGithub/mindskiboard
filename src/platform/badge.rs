//! Tray badge for Physical Keyboard Remapping on Windows: a 32x32 icon with
//! the active language code (EN/TH/KO/JA/ZH) drawn from a tiny built-in font, so no
//! font or image library is needed. Pixels are 0xAARRGGBB (BGRA in memory).

pub const SIZE: usize = 32;
/// Accent background (#2563EB), opaque.
pub const BACKGROUND: u32 = 0xFF25_63EB;
pub const FOREGROUND: u32 = 0xFFFF_FFFF;
const SCALE: usize = 4;
const TOP: usize = 6;
const LEFTS: [usize; 2] = [2, 18];
const RADIUS: usize = 6;

/// 3x5 glyphs, one row per entry, most significant of 3 bits = left column.
fn glyph(letter: char) -> Option<[u8; 5]> {
    Some(match letter {
        'E' => [0b111, 0b100, 0b110, 0b100, 0b111],
        'N' => [0b101, 0b111, 0b111, 0b111, 0b101],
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

/// Whether (x, y) is inside the rounded square.
fn inside(x: usize, y: usize) -> bool {
    let cx = x.clamp(RADIUS, SIZE - 1 - RADIUS);
    let cy = y.clamp(RADIUS, SIZE - 1 - RADIUS);
    let (dx, dy) = (x.abs_diff(cx), y.abs_diff(cy));
    dx * dx + dy * dy <= RADIUS * RADIUS
}

/// Pixels for a two-letter code, row-major, or `None` for other codes.
pub fn badge_pixels(code: &str) -> Option<Vec<u32>> {
    let letters: Vec<char> = code.chars().collect();
    let [first, second] = letters.as_slice() else {
        return None;
    };
    let glyphs = [glyph(*first)?, glyph(*second)?];
    let mut pixels: Vec<u32> = (0..SIZE * SIZE)
        .map(|i| {
            if inside(i % SIZE, i / SIZE) {
                BACKGROUND
            } else {
                0
            }
        })
        .collect();
    for (rows, left) in glyphs.iter().zip(LEFTS) {
        for (row, bits) in rows.iter().enumerate() {
            for column in 0..3 {
                if bits & (0b100 >> column) == 0 {
                    continue;
                }
                for dy in 0..SCALE {
                    for dx in 0..SCALE {
                        let x = left + column * SCALE + dx;
                        let y = TOP + row * SCALE + dy;
                        pixels[y * SIZE + x] = FOREGROUND;
                    }
                }
            }
        }
    }
    Some(pixels)
}

#[cfg(test)]
mod tests {
    use super::{BACKGROUND, FOREGROUND, SIZE, badge_pixels};

    #[test]
    fn badge_is_square_with_transparent_corners() {
        let pixels = badge_pixels("KO").unwrap();
        assert_eq!(pixels.len(), SIZE * SIZE);
        assert_eq!(pixels[0] >> 24, 0);
        assert_eq!(pixels[SIZE * SIZE / 2 + 1], BACKGROUND);
    }

    #[test]
    fn badge_draws_both_letters() {
        let pixels = badge_pixels("TH").unwrap();
        // Top-left cell of T (row 0, column 0 of the glyph) is lit.
        assert_eq!(pixels[6 * SIZE + 2], FOREGROUND);
        // H's top-middle cell (column 1) is unlit.
        assert_eq!(pixels[6 * SIZE + 18 + 4], BACKGROUND);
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
