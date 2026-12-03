//! Luminance and contrast choices for labels drawn on a transparent desktop surface.

pub fn luminance([r, g, b]: [u8; 3]) -> f32 {
    fn linear(value: u8) -> f32 {
        let c = f32::from(value) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

/// Near the crossover, keep the previous ink if the gain in contrast is small.
pub fn dark_ink(y: Option<f32>, previous: Option<bool>) -> bool {
    let Some(y) = y else {
        return previous.unwrap_or(false);
    };
    let dark = (y + 0.05) / (luminance([13, 16, 20]) + 0.05);
    let light = 1.05 / (y + 0.05);
    match previous {
        Some(true) if dark >= 4.0 && light < dark * 1.15 => true,
        Some(false) if light >= 4.0 && dark < light * 1.15 => false,
        _ => dark >= light,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn contrasts_with_each_label_and_stays_steady_at_the_crossover() {
        assert!(!dark_ink(Some(luminance([9; 3])), Some(true)));
        assert!(dark_ink(Some(luminance([248; 3])), Some(false)));
        assert!(dark_ink(Some(0.188), Some(true)));
        assert!(!dark_ink(Some(0.188), Some(false)));
        assert!(dark_ink(None, Some(true)));
        assert!(!dark_ink(None, None));
    }
}
