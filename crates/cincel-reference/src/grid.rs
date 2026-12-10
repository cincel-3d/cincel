//! The A1–H8 style grid laid over each reference view. Agents name places by cell ("the barrel is
//! E3:H4") instead of guessing coordinates; the grid roughly doubles their localization accuracy.

use crate::mask::PixelBox;

/// Cells along the longer side of a view; the shorter side gets as many square cells as fit.
pub const CELLS_ON_LONG_SIDE: usize = 8;
const COLUMN_LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid {
    pub columns: usize,
    pub rows: usize,
    /// Cell side in pixels of the region the grid covers.
    pub cell_px: f64,
}

impl Grid {
    pub fn over(width: usize, height: usize) -> Grid {
        let cell_px = width.max(height) as f64 / CELLS_ON_LONG_SIDE as f64;
        Grid {
            columns: (width as f64 / cell_px).ceil().max(1.0) as usize,
            rows: (height as f64 / cell_px).ceil().max(1.0) as usize,
            cell_px,
        }
    }

    pub fn column_name(column: usize) -> char {
        COLUMN_LETTERS[column % COLUMN_LETTERS.len()] as char
    }

    pub fn cell_name(column: usize, row: usize) -> String {
        format!("{}{}", Grid::column_name(column), row + 1)
    }

    /// Pixel rectangle (region coordinates) covered by `A1`, `E3:H4` or `h4:e3`.
    pub fn parse_range(&self, text: &str, width: usize, height: usize) -> Result<PixelBox, String> {
        let (first, last) = text.split_once(':').unwrap_or((text, text));
        let (column_a, row_a) = self.parse_cell(first.trim())?;
        let (column_b, row_b) = self.parse_cell(last.trim())?;
        let to_px = |cell: usize, limit: usize| ((cell as f64 * self.cell_px).round() as usize).min(limit);
        Ok(PixelBox {
            left: to_px(column_a.min(column_b), width),
            top: to_px(row_a.min(row_b), height),
            right: to_px(column_a.max(column_b) + 1, width),
            bottom: to_px(row_a.max(row_b) + 1, height),
        })
    }

    /// Cell range covering a pixel rectangle, clamped to the grid: `E3:H4`, or `E3` for one cell.
    pub fn range_name(&self, area: PixelBox) -> String {
        let cell = |px: usize, count: usize| ((px as f64 / self.cell_px) as usize).min(count - 1);
        let (first, last) = (
            Grid::cell_name(cell(area.left, self.columns), cell(area.top, self.rows)),
            Grid::cell_name(
                cell(area.right.saturating_sub(1), self.columns),
                cell(area.bottom.saturating_sub(1), self.rows),
            ),
        );
        if first == last { first } else { format!("{first}:{last}") }
    }

    fn parse_cell(&self, text: &str) -> Result<(usize, usize), String> {
        let invalid = || {
            format!(
                "cell `{text}` is not valid; use a letter A-{} and a row 1-{}",
                Grid::column_name(self.columns - 1),
                self.rows
            )
        };
        let mut characters = text.chars();
        let letter = characters.next().ok_or_else(invalid)?.to_ascii_uppercase();
        let column = COLUMN_LETTERS.iter().position(|candidate| *candidate as char == letter).ok_or_else(invalid)?;
        let row: usize = characters.as_str().parse().map_err(|_| invalid())?;
        if column >= self.columns || row == 0 || row > self.rows {
            return Err(invalid());
        }
        Ok((column, row - 1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_round_trip() {
        let grid = Grid::over(400, 200);
        assert_eq!((grid.columns, grid.rows), (8, 4));
        let area = grid.parse_range("h4:e3", 400, 200).unwrap();
        assert_eq!(area, PixelBox { left: 200, top: 100, right: 400, bottom: 200 });
        assert_eq!(grid.range_name(area), "E3:H4");
        assert!(grid.parse_range("I1", 400, 200).unwrap_err().contains("A-H"));
    }
}
