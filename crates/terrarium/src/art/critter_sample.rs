//! The look of the critters (W4), drawn without a window: every animal on one
//! sheet, and a shore with all of them about.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::art::canvas::luma;
    use crate::art::kit::SEASONS;
    use crate::art::preview::Light;
    use terrarium_core::time::Season;

    #[test]
    fn the_sheet_and_the_shore_draw_in_every_season() {
        for s in SEASONS {
            assert!(sheet(s).w > 1000, "{s:?}");
            assert!(shore(s, Light::Day, 2.0).w > 1000, "{s:?}");
        }
    }

    #[test]
    fn the_shore_is_darker_at_night_and_something_moves() {
        let mean = |c: &crate::art::canvas::Canvas| {
            (0..500).map(|i| luma(c.rgb(i * 2, 400))).sum::<f32>() / 500.0
        };
        let day = shore(Season::Summer, Light::Day, 2.0);
        let night = shore(Season::Summer, Light::Night, 2.0);
        assert!(mean(&night) < mean(&day) * 0.8);
        for light in [Light::Day, Light::Night] {
            let (a, b) = (
                shore(Season::Summer, light, 2.0),
                shore(Season::Summer, light, 2.4),
            );
            assert_ne!(a.rgba(), b.rgba(), "{light:?}");
        }
    }
}
