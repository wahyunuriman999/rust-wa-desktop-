pub const ICON_SIZE: u32 = 64;

const BASE_ICON_RGBA: &[u8] = include_bytes!("../assets/icon_64.rgba");
const RED: [u8; 4] = [234, 67, 53, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];

/// Returns the 64x64 RGBA WA x Rust icon matching the embedded `.exe` resource pixel-for-pixel.
pub fn generate_rgba_icon() -> Vec<u8> {
    BASE_ICON_RGBA.to_vec()
}

/// Same 64x64 WA x Rust icon with a crisp unread notification dot in the top-right corner.
pub fn generate_rgba_icon_with_badge() -> Vec<u8> {
    let mut rgba = BASE_ICON_RGBA.to_vec();
    let cx = 51.0_f32;
    let cy = 13.0_f32;

    for y in 0..ICON_SIZE {
        for x in 0..ICON_SIZE {
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            let idx = ((y * ICON_SIZE + x) * 4) as usize;

            if dist <= 9.0 {
                rgba[idx..idx + 4].copy_from_slice(&RED);
            } else if dist <= 12.0 {
                rgba[idx..idx + 4].copy_from_slice(&WHITE);
            }
        }
    }

    rgba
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
        assert_eq!(pixel(&generate_rgba_icon_with_badge(), 51, 13), RED);
        assert_ne!(pixel(&generate_rgba_icon(), 51, 13), RED);
    }
}
