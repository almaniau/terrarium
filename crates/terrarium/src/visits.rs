//! What is said about visitors: a name over the one the mouse is on, what
//! they just left, and how many more would come for something in hand.

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::WINDOWS;
    use macroquad::prelude::*;

    #[test]
    fn how_many_more_would_come_is_over_the_price_and_on_the_screen() {
        for (screen, s) in WINDOWS {
            let whole = Rect::new(0.0, 0.0, screen.x, screen.y);
            for at in [
                vec2(0.0, 60.0),
                screen * 0.5,
                vec2(screen.x - 90.0 * s, 0.0),
            ] {
                let price = Rect::new(at.x, at.y, 80.0 * s, 30.0 * s);
                let r = More::new(1, false).frame(price, screen, s).rect();
                assert!(crate::ui::tests::inside(&r, &whole), "{screen} {at}");
                assert!(!r.overlaps(&price), "{screen} {at}");
            }
        }
    }

    #[test]
    fn the_little_boards_have_no_holes() {
        for n in [1, 2, 12] {
            let c = More::new(n, false).paint();
            let mid = |x: i32| c.get(x, c.h / 2).is_some_and(|p| p[3] == 255);
            assert!((8..c.w - 8).all(mid), "+{n}");
        }
    }
}
