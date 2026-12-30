//! People at work, one picture for each moment of a round, and when each is
//! seen: for the listening page, where the sounds go with them.

use terrarium_core::neighbors::Personality;

use super::acts::{self, Act, Age, Frame, Prop};
use super::book::{self, HEIGHT, Pose, View, WIDTH};
use super::canvas::Canvas;
use super::props;

const WORK: [(Act, &str); 4] = [
    (Act::Chop, "cheery"),
    (Act::Mine, "gruff"),
    (Act::Hammer, "sporty"),
    (Act::Dig, "gentle"),
];
/// Texels to a cell, and what is left over the head and beside the feet.
const CELL: (i32, i32) = (WIDTH + 12, HEIGHT + 6);
const FEET: i32 = 4;

/// The moments of a round, and when each begins (s from the start).
fn moments(act: Act) -> Vec<(f64, Frame)> {
    let at = |t: f64| Frame {
        pose: Pose {
            blink: false,
            ..acts::frame(act, Personality::Gruff, 0, Age::Adult, t).pose
        },
        ..acts::frame(act, Personality::Gruff, 0, Age::Adult, t)
    };
    // Villager 0 is not ahead of the clock.
    let first = acts::first_blow(act, 0, 0.0).unwrap_or(0.0);
    let round = acts::first_blow(act, 0, first + 0.1).unwrap_or(0.0) - first;
    let mut out: Vec<(f64, Frame)> = Vec::new();
    for i in 0..(round * 100.0) as u32 {
        let t = f64::from(i) / 100.0;
        if out.last().is_none_or(|l| l.1 != at(t)) {
            out.push((t, at(t)));
        }
    }
    out
}

fn draw(c: &mut Canvas, (x, y): (i32, i32), who: &str, f: &Frame) {
    let book = book::embedded_book();
    let look = book.dressed(book.variant(who, 3));
    let pose = Pose {
        view: View::Side,
        ..f.pose
    };
    let (left, top) = (x + 2, y + CELL.1 - FEET - HEIGHT + f.lift);
    c.oval_a(left + WIDTH / 2, y + CELL.1 - FEET, 7, 2, [40, 62, 72], 0.3);
    look.draw(c, left, top, pose);
    if let Some((tool, i)) = f.prop {
        let art = props::embedded();
        let p = &art.frames(tool)[i];
        p.grid
            .draw(c, left + p.at.0, top + p.at.1, &|ch| art.color(ch));
    }
}

/// A row for each kind of work. What is printed says when each cell is seen,
/// and when a blow lands.
pub fn all() -> Vec<(String, Canvas)> {
    let rows: Vec<_> = WORK.iter().map(|w| moments(w.0)).collect();
    let most = rows.iter().map(Vec::len).max().unwrap_or(0) as i32;
    let mut c = Canvas::new(CELL.0 * most, CELL.1 * WORK.len() as i32);
    c.rect(0, 0, c.w, c.h, [126, 192, 98]);
    for ((row, (act, who)), y) in rows.iter().zip(WORK).zip(0..) {
        for ((_, f), x) in row.iter().zip(0..) {
            draw(&mut c, (x * CELL.0, y * CELL.1), who, f);
        }
        let times: Vec<String> = row.iter().map(|m| format!("{:.2}", m.0)).collect();
        let first = acts::first_blow(act, 0, 0.0).unwrap_or(0.0);
        let round = acts::first_blow(act, 0, first + 0.1).unwrap_or(0.0) - first;
        let (mut blows, mut t) = (Vec::new(), 0.0);
        for _ in 0..acts::blows(act) {
            t = acts::next_blow(act, 0, t).unwrap_or(0.0);
            blows.push(format!("{t:.3}"));
            t += 0.01;
        }
        let tool = row[0].1.prop.map_or(Prop::Axe, |p| p.0);
        println!(
            "swing {act:?} {tool:?} round {round:.2} seen {} blows {}",
            times.join(","),
            blows.join(",")
        );
    }
    vec![("swings".into(), c)]
}
