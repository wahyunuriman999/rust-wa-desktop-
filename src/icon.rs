pub const ICON_SIZE: u32 = 32;

/// Generates a 32x32 RGBA badge icon in memory so the binary needs no external asset files.
pub fn generate_rgba_icon() -> Vec<u8> {
    let size = ICON_SIZE as i32;
    let center = (size - 1) as f32 / 2.0;
    let outer_radius = 14.5_f32;
    let inner_ring = 9.2_f32;
    let inner_hole = 6.5_f32;

    let mut rgba = Vec::with_capacity((ICON_SIZE * ICON_SIZE * 4) as usize);

    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - center;
            let dy = y as f32 - center;
            let dist = (dx * dx + dy * dy).sqrt();

            // Green circular badge (#25D366) with a clean white speech-bubble ring.
            let in_badge = dist <= outer_radius;
            let in_ring = dist <= inner_ring && dist >= inner_hole;
            let in_tail = x >= 6 && x <= 11 && y >= 20 && y <= 25 && (x - y).abs() <= 2;

            if in_ring || in_tail {
                rgba.extend_from_slice(&[255, 255, 255, 255]);
            } else if in_badge {
                rgba.extend_from_slice(&[37, 211, 102, 255]);
            } else {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
            }
        }
    }

    rgba
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_expected_rgba_buffer_size() {
        let buf = generate_rgba_icon();
        assert_eq!(buf.len(), (ICON_SIZE * ICON_SIZE * 4) as usize);
    }
}
