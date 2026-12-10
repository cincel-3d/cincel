//! How an agent names a part's art in one view: painted region numbers ("2 3"), or grid cells when
//! one painted region holds several parts ("E3", "E3:H4 -F4"). A cell is a point on the part, a
//! range a box around it, and a leading "-" a cell that belongs to something else.

use crate::sheet::ReferenceView;

#[derive(Debug, Clone, PartialEq)]
pub enum ArtPick {
    /// Painted regions, 1-based as numbered in the grid picture.
    Regions(Vec<u32>),
    Cells(CellPick),
}

/// Cells in the view's region pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct CellPick {
    /// `[left, top, right, bottom]` around the part.
    pub area: Option<[f64; 4]>,
    pub points: Vec<CellPoint>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CellPoint {
    /// The cell as the agent wrote it, for messages.
    pub cell: String,
    pub at: [f64; 2],
    /// False for a point the part must leave out.
    pub include: bool,
}

/// Reads the words after the view name: all region numbers, or all cells.
pub fn parse_pick(view: &ReferenceView, words: &[&str]) -> Result<ArtPick, String> {
    let is_number = |word: &&str| word.trim_start_matches('#').chars().all(|character| character.is_ascii_digit());
    if words.is_empty() {
        return Err(
            "names nothing; use region numbers (\"front 2 3\") or cells (\"front E3\", \"front E3:H4 -F4\")".into()
        );
    }
    if words.iter().all(is_number) {
        return region_numbers(view, words).map(ArtPick::Regions);
    }
    if words.iter().any(is_number) {
        return Err(format!("mixes region numbers and cells in `{}`; use one or the other", words.join(" ")));
    }
    cell_pick(view, words).map(ArtPick::Cells)
}

fn region_numbers(view: &ReferenceView, words: &[&str]) -> Result<Vec<u32>, String> {
    words
        .iter()
        .map(|word| {
            let number: u32 =
                word.trim_start_matches('#').parse().map_err(|_| format!("`{word}` is not a region number"))?;
            if number == 0 || number > view.regions.count {
                return Err(format!("region {number} does not exist in this view (it has 1-{})", view.regions.count));
            }
            Ok(number)
        })
        .collect()
}

fn cell_pick(view: &ReferenceView, words: &[&str]) -> Result<CellPick, String> {
    let (width, height) = (view.region.width(), view.region.height());
    let mut pick = CellPick { area: None, points: Vec::new() };
    for word in words {
        let (include, cells) = match word.strip_prefix('-') {
            Some(rest) => (false, rest),
            None => (true, *word),
        };
        let cell_box = view.grid.parse_range(cells, width, height)?;
        if !cells.contains(':') {
            pick.points.push(CellPoint { cell: cells.to_uppercase(), at: cell_box.center(), include });
            continue;
        }
        if !include {
            return Err(format!("`{word}`: only single cells can be left out, not ranges"));
        }
        if pick.area.is_some() {
            return Err(format!("`{}` has two ranges; give one box per part and view", words.join(" ")));
        }
        let [left, top, right, bottom] = [cell_box.left, cell_box.top, cell_box.right, cell_box.bottom];
        pick.area = Some([left as f64, top as f64, right as f64, bottom as f64]);
    }
    if pick.area.is_none() && pick.points.iter().all(|point| !point.include) {
        return Err(format!("`{}` only leaves cells out; add a cell or a range on the part", words.join(" ")));
    }
    Ok(pick)
}
