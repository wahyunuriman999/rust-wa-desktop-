pub const ICON_SIZE: u32 = 32;

const GREEN: [u8; 4] = [37, 211, 102, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];
const RED: [u8; 4] = [234, 67, 53, 255];
const CLEAR: [u8; 4] = [0, 0, 0, 0];

/// Generates a 32x32 RGBA badge icon in memory so the binary needs no external asset files.
pub fn generate_rgba_icon() -> Vec<u8> {
    render(false)
}

/// Same icon with a red dot in the top-right corner, used when there are unread chats.
pub fn generate_rgba_icon_with_badge() -> Vec<u8> {
    render(true)
}

fn render(with_badge: bool) -> Vec<u8> {
    let size = ICON_SIZE as i32;
    let center = (size - 1) as f32 / 2.0;
    let mut rgba = Vec::with_capacity((ICON_SIZE * ICON_SIZE * 4) as usize);

    for y in 0..size {
        for x in 0..size {
            let dist = distance(x, y, center, center);
            let in_badge = dist <= 14.5;
            let in_ring = (6.5..=9.2).contains(&dist);
            let in_tail = (6..=11).contains(&x) && (20..=25).contains(&y) && (x - y).abs() <= 2;

            let mut pixel = if in_ring || in_tail {
                WHITE
            } else if in_badge {
                GREEN
            } else {
                CLEAR
            };

            if with_badge {
                let dot = distance(x, y, 25.0, 6.0);
                if dot <= 5.0 {
                    pixel = RED;
                } else if dot <= 6.5 {
                    pixel = WHITE;
                }
            }

            rgba.extend_from_slice(&pixel);
        }
    }

    rgba
}

fn distance(x: i32, y: i32, cx: f32, cy: f32) -> f32 {
    let dx = x as f32 - cx;
    let dy = y as f32 - cy;
    (dx * dx + dy * dy).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(buf: &[u8], x: u32, y: u32) -> &[u8] {
        let i = ((y * ICON_SIZE + x) * 4) as usize;
        &buf[i..i + 4]
    }

    #[test]
    fn generates_expected_rgba_buffer_size() {
        assert_eq!(generate_rgba_icon().len(), (ICON_SIZE * ICON_SIZE * 4) as usize);
        assert_eq!(
            generate_rgba_icon_with_badge().len(),
            (ICON_SIZE * ICON_SIZE * 4) as usize
        );
    }

    #[test]
    fn badge_variant_has_red_dot_top_right() {
        assert_eq!(pixel(&generate_rgba_icon_with_badge(), 25, 6), RED);
        assert_ne!(pixel(&generate_rgba_icon(), 25, 6), RED);
    }
}
