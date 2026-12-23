//! Cutting a large drawing into sheets that are glued together.

/// A sheet of paper in millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sheet {
    /// Extent along the cloth.
    pub width: f64,
    /// Extent across the cloth.
    pub height: f64,
    /// Border that printers cannot reach.
    pub margin: f64,
    /// Part that neighbouring sheets share.
    pub overlap: f64,
}

/// Longest page of a PDF file is 14 400 points, which is 5.08 m.
const LONGEST_PAGE: f64 = 5_000.0;

impl Sheet {
    /// A4, upright.
    pub const A4: Self = Self {
        width: 210.0,
        height: 297.0,
        margin: 10.0,
        overlap: 10.0,
    };
    /// A3, upright.
    pub const A3: Self = Self {
        width: 297.0,
        height: 420.0,
        margin: 10.0,
        overlap: 10.0,
    };

    /// A roll that is as wide as the drawing. Long drawings are cut into
    /// several pages.
    #[must_use]
    pub fn roll(length: f64, width: f64) -> Self {
        let margin = 10.0;
        Self {
            width: (length + 2.0 * margin).min(LONGEST_PAGE),
            height: width + 2.0 * margin,
            margin,
            overlap: 10.0,
        }
    }

    /// The part that is printed on.
    #[must_use]
    pub fn printed(&self) -> (f64, f64) {
        (
            self.width - 2.0 * self.margin,
            self.height - 2.0 * self.margin,
        )
    }
}

/// The part of a drawing on one sheet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tile {
    /// Counted from the start of the cloth.
    pub column: u32,
    /// Counted from the upper side of the cloth.
    pub row: u32,
    /// Smallest x and y.
    pub min: (f64, f64),
    /// Largest x and y.
    pub max: (f64, f64),
}

impl Tile {
    /// Its name on the sheet, for example `B8`.
    #[must_use]
    pub fn name(&self) -> String {
        let row = char::from_u32('A' as u32 + self.row).unwrap_or('?');
        format!("{row}{}", self.column + 1)
    }
}

/// All sheets of a drawing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tiles {
    /// The paper.
    pub sheet: Sheet,
    /// Sheets along the cloth.
    pub columns: u32,
    /// Sheets across the cloth.
    pub rows: u32,
    width: f64,
}

impl Tiles {
    /// Covers a drawing with sheets.
    #[must_use]
    pub fn new(sheet: Sheet, length: f64, width: f64) -> Self {
        let (printed_x, printed_y) = sheet.printed();
        let count = |extent: f64, printed: f64| {
            // A hair of rounding must not cost a row of sheets.
            let sheets = (extent - sheet.overlap - 1e-6) / (printed - sheet.overlap);
            sheets.ceil().max(1.0) as u32
        };
        Self {
            sheet,
            columns: count(length, printed_x),
            rows: count(width, printed_y),
            width,
        }
    }

    /// The sheets, row by row.
    pub fn iter(&self) -> impl Iterator<Item = Tile> + '_ {
        (0..self.rows)
            .flat_map(move |row| (0..self.columns).map(move |column| self.tile(column, row)))
    }

    /// One sheet.
    #[must_use]
    pub fn tile(&self, column: u32, row: u32) -> Tile {
        let (printed_x, printed_y) = self.sheet.printed();
        let left = f64::from(column) * (printed_x - self.sheet.overlap);
        let top = self.width - f64::from(row) * (printed_y - self.sheet.overlap);
        Tile {
            column,
            row,
            min: (left, top - printed_y),
            max: (left + printed_x, top),
        }
    }

    /// Points in the middle of the overlaps. They are printed on every sheet
    /// that contains them, and lie on each other when the sheets are glued.
    #[must_use]
    pub fn registration_marks(&self, tile: &Tile) -> Vec<(f64, f64)> {
        let half = self.sheet.overlap / 2.0;
        let xs = [
            (tile.column > 0).then_some(tile.min.0 + half),
            (tile.column + 1 < self.columns).then_some(tile.max.0 - half),
        ];
        let ys = [
            (tile.row > 0).then_some(tile.max.1 - half),
            (tile.row + 1 < self.rows).then_some(tile.min.1 + half),
        ];
        let (width, height) = self.sheet.printed();
        // Without a neighbour above or beside, the mark sits near the corner.
        let inner = |min: f64, extent: f64| [min + extent * 0.1, min + extent * 0.9];
        let mut marks = Vec::new();
        for x in xs.iter().flatten() {
            for y in inner(tile.min.1, height) {
                marks.push((*x, y));
            }
        }
        for y in ys.iter().flatten() {
            for x in inner(tile.min.0, width) {
                marks.push((x, *y));
            }
        }
        marks
    }
}
