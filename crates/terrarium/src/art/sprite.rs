//! Hand-placed pixel sprites written as text grids: one character per pixel,
//! '.' for transparent, any other character looked up in a palette.

use super::canvas::{Canvas, Rgb};

#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    w: i32,
    rows: Vec<Vec<char>>,
}

#[derive(Debug, PartialEq)]
pub enum SpriteError {
    Empty,
    Ragged {
        row: usize,
        width: usize,
        expected: usize,
    },
    Unknown {
        ch: char,
        row: usize,
        col: usize,
    },
}

impl std::fmt::Display for SpriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SpriteError::Empty => write!(f, "empty sprite"),
            SpriteError::Ragged {
                row,
                width,
                expected,
            } => write!(f, "row {row} is {width} wide, expected {expected}"),
            SpriteError::Unknown { ch, row, col } => {
                write!(f, "no color for '{ch}' at row {row}, column {col}")
            }
        }
    }
}

impl Grid {
    pub fn parse<S: AsRef<str>>(rows: &[S]) -> Result<Grid, SpriteError> {
        let rows: Vec<Vec<char>> = rows.iter().map(|r| r.as_ref().chars().collect()).collect();
        let expected = rows.first().map_or(0, Vec::len);
        if expected == 0 {
            return Err(SpriteError::Empty);
        }
        if let Some((row, r)) = rows.iter().enumerate().find(|(_, r)| r.len() != expected) {
            return Err(SpriteError::Ragged {
                row,
                width: r.len(),
                expected,
            });
        }
        Ok(Grid {
            w: expected as i32,
            rows,
        })
    }

    pub fn w(&self) -> i32 {
        self.w
    }

    #[cfg(test)]
    pub fn h(&self) -> i32 {
        self.rows.len() as i32
    }

    fn pixels(&self) -> impl Iterator<Item = (usize, usize, char)> + '_ {
        self.rows.iter().enumerate().flat_map(|(row, r)| {
            r.iter()
                .enumerate()
                .filter(|(_, ch)| **ch != '.')
                .map(move |(col, ch)| (row, col, *ch))
        })
    }

    /// Fails on the first character `pal` has no color for.
    pub fn check(&self, pal: &dyn Fn(char) -> Option<Rgb>) -> Result<(), SpriteError> {
        match self.pixels().find(|&(_, _, ch)| pal(ch).is_none()) {
            Some((row, col, ch)) => Err(SpriteError::Unknown { ch, row, col }),
            None => Ok(()),
        }
    }

    /// Draws with the top-left at (x, y); unknown characters are skipped.
    pub fn draw(&self, c: &mut Canvas, x: i32, y: i32, pal: &dyn Fn(char) -> Option<Rgb>) {
        for (row, col, ch) in self.pixels() {
            if let Some(rgb) = pal(ch) {
                c.put(x + col as i32, y + row as i32, rgb);
            }
        }
    }

    /// True where the sprite has a pixel, row by row.
    pub fn mask(&self) -> Vec<bool> {
        self.rows.iter().flatten().map(|ch| *ch != '.').collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pal(ch: char) -> Option<Rgb> {
        match ch {
            'o' => Some([1, 1, 1]),
            's' => Some([200, 150, 120]),
            _ => None,
        }
    }

    #[test]
    fn parses_size() {
        let g = Grid::parse(&[".o.", "oso"]).unwrap();
        assert_eq!((g.w(), g.h()), (3, 2));
    }

    #[test]
    fn rejects_empty_and_ragged() {
        assert_eq!(Grid::parse::<&str>(&[]), Err(SpriteError::Empty));
        assert_eq!(
            Grid::parse(&["ooo", "oo"]),
            Err(SpriteError::Ragged {
                row: 1,
                width: 2,
                expected: 3
            })
        );
    }

    #[test]
    fn check_names_the_unknown_character() {
        let g = Grid::parse(&["oo", "oz"]).unwrap();
        assert_eq!(
            g.check(&pal),
            Err(SpriteError::Unknown {
                ch: 'z',
                row: 1,
                col: 1
            })
        );
        assert!(Grid::parse(&[".o", "so"]).unwrap().check(&pal).is_ok());
    }

    #[test]
    fn draw_leaves_dots_transparent() {
        let g = Grid::parse(&[".s"]).unwrap();
        let mut c = Canvas::filled(4, 2, [9, 9, 9]);
        g.draw(&mut c, 2, 1, &pal);
        assert_eq!(c.rgb(2, 1), [9, 9, 9]);
        assert_eq!(c.rgb(3, 1), [200, 150, 120]);
    }

    #[test]
    fn mask_marks_pixels() {
        let g = Grid::parse(&[".o", "s."]).unwrap();
        assert_eq!(g.mask(), vec![false, true, true, false]);
    }
}
