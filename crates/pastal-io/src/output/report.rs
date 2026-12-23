//! The cloth report as CSV and as PDF.

use krilla::{Document, metadata::Metadata, page::PageSettings};

use super::pdf::{PdfError, Pencil, fill, pen, text_width};

/// A4, upright, in millimetres.
const PAGE: (f64, f64) = (210.0, 297.0);
const MARGIN: f64 = 18.0;
const LINE: f64 = 7.5;
/// Height of the capital letters in a table.
const CELL: f64 = 2.8;
/// Between two columns, at least.
const GAP: f64 = 1.5;

/// What the report contains. All values are texts in the language and number
/// format of the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// The headline.
    pub title: String,
    /// Lines below the headline.
    pub facts: Vec<String>,
    /// The tables.
    pub tables: Vec<Table>,
}

/// A table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    /// Its heading.
    pub title: String,
    /// The heads of its columns. The first column is text, the others hold
    /// numbers.
    pub head: Vec<String>,
    /// The rows.
    pub rows: Vec<Row>,
}

/// A row of a table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// One text per column.
    pub cells: Vec<String>,
    /// Whether it adds up the rows above.
    pub total: bool,
}

/// All tables as CSV for spreadsheets. `separator` is a semicolon where the
/// comma is used for decimals. Starts with a byte order mark, because
/// spreadsheet programs would read the letters wrongly without it.
#[must_use]
pub fn report_csv(report: &Report, separator: char) -> String {
    let mut file = String::from('\u{feff}');
    let mut line = |cells: &[String]| {
        let cells: Vec<_> = cells.iter().map(|c| cell(c, separator)).collect();
        file.push_str(&cells.join(&separator.to_string()));
        file.push_str("\r\n");
    };
    for (index, table) in report.tables.iter().enumerate() {
        if index > 0 {
            line(&[]);
        }
        line(std::slice::from_ref(&table.title));
        line(&table.head);
        for row in &table.rows {
            line(&row.cells);
        }
    }
    file
}

/// Quotes a cell where necessary. A spreadsheet would run a text that starts
/// like a formula, and names come from pattern files of other people.
fn cell(text: &str, separator: char) -> String {
    let number = text.trim_start_matches('-');
    let is_number = number.starts_with(|c: char| c.is_ascii_digit());
    let formula = text.starts_with(['=', '+', '-', '@', '\t', '\r']) && !is_number;
    let text = if formula {
        format!("'{text}")
    } else {
        text.to_owned()
    };
    if text.contains([separator, '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text
    }
}

/// The report on A4 pages.
///
/// # Errors
///
/// Fails if the file cannot be made.
pub fn report_pdf(report: &Report, language: &str) -> Result<Vec<u8>, PdfError> {
    let mut document = Document::new();
    document.set_metadata(
        Metadata::new()
            .title(report.title.clone())
            .language(language.to_owned()),
    );
    for page in layout(report)? {
        let points = |mm: f64| (mm * super::pdf::POINTS) as f32;
        let settings = PageSettings::from_wh(points(PAGE.0), points(PAGE.1));
        let settings = settings.ok_or_else(|| PdfError::Write("the page has no size".into()))?;
        let mut sheet = document.start_page_with(settings);
        let mut surface = sheet.surface();
        let mut pencil = Pencil {
            surface: &mut surface,
        };
        for item in &page {
            match item {
                Item::Text {
                    at,
                    height,
                    bold,
                    right,
                    text,
                } => {
                    let weight = if *bold { 700.0 } else { 400.0 };
                    let (mut x, y) = *at;
                    if *right {
                        x -= text_width(text, *height, weight)?;
                    }
                    pencil.surface.set_stroke(None);
                    pencil.surface.set_fill(fill(0));
                    pencil.text((x, y), *height, weight, text)?;
                }
                Item::Rule { y, strong } => {
                    pencil.surface.set_fill(None);
                    pencil
                        .surface
                        .set_stroke(pen(if *strong { 0.5 } else { 0.15 }, 60));
                    pencil.line(&[(MARGIN, *y), (PAGE.0 - MARGIN, *y)], false);
                }
            }
        }
        surface.finish();
        sheet.finish();
    }
    document
        .finish()
        .map_err(|e| PdfError::Write(format!("{e:?}")))
}

#[derive(Debug, Clone, PartialEq)]
enum Item {
    Text {
        at: (f64, f64),
        height: f64,
        bold: bool,
        /// The text ends at `at` instead of starting there.
        right: bool,
        text: String,
    },
    Rule {
        y: f64,
        strong: bool,
    },
}

/// Distributes the report over pages. The head of a table is repeated on
/// every page.
fn layout(report: &Report) -> Result<Vec<Vec<Item>>, PdfError> {
    let mut pages = vec![Vec::new()];
    let mut y = MARGIN + 6.0;
    let text = |at, height, bold, text: &str| Item::Text {
        at,
        height,
        bold,
        right: false,
        text: text.to_owned(),
    };
    let mut put = |new_page: bool, item: Option<Item>| {
        if new_page {
            pages.push(Vec::new());
        }
        if let (Some(page), Some(item)) = (pages.last_mut(), item) {
            page.push(item);
        }
    };
    put(false, Some(text((MARGIN, y), 5.5, true, &report.title)));
    y += 4.0;
    for fact in &report.facts {
        y += 6.0;
        put(false, Some(text((MARGIN, y), 2.8, false, fact)));
    }
    let bottom = PAGE.1 - MARGIN;
    for table in &report.tables {
        y += 14.0;
        // A heading never stands alone at the end of a page.
        if y + 4.0 * LINE > bottom {
            put(true, None);
            y = MARGIN + 6.0;
        }
        put(false, Some(text((MARGIN, y), 4.0, true, &table.title)));
        y += LINE;
        let head = Row {
            cells: table.head.clone(),
            total: true,
        };
        let mut rows = vec![&head];
        rows.extend(&table.rows);
        let mut index = 0;
        while let Some(row) = rows.get(index) {
            if y > bottom {
                put(true, None);
                y = MARGIN + 6.0;
                if index > 0 {
                    for item in row_items(&head, y)? {
                        put(false, Some(item));
                    }
                    y += LINE;
                }
            }
            for item in row_items(row, y)? {
                put(false, Some(item));
            }
            y += LINE;
            index += 1;
        }
    }
    Ok(pages)
}

fn row_items(row: &Row, y: f64) -> Result<Vec<Item>, PdfError> {
    let columns = row.cells.len().max(2);
    // The first column holds names and gets twice the room.
    let room = (PAGE.0 - 2.0 * MARGIN) / (columns as f64 + 1.0);
    let weight = if row.total { 700.0 } else { 400.0 };
    let mut items = Vec::with_capacity(row.cells.len() + 1);
    for (column, cell) in row.cells.iter().enumerate() {
        let (x, own) = if column == 0 {
            (MARGIN, room * 2.0)
        } else {
            (MARGIN + room * (column as f64 + 2.0), room)
        };
        items.push(Item::Text {
            at: (x, y),
            height: fitting(cell, own - GAP, weight)?,
            bold: row.total,
            right: column > 0,
            text: cell.clone(),
        });
    }
    items.push(Item::Rule {
        y: y + 2.4,
        strong: row.total,
    });
    Ok(items)
}

/// The height at which a cell fits its column. A smaller text can still be
/// read or enlarged, but a number that was cut off would be wrong.
fn fitting(text: &str, room: f64, weight: f32) -> Result<f64, PdfError> {
    let width = text_width(text, CELL, weight)?;
    Ok(if width > room {
        CELL * room / width
    } else {
        CELL
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_cells_become_smaller_and_stay_complete() -> Result<(), PdfError> {
        let mut cells = vec!["ARKA BEDEN SOL ÜST PARÇA, ASTARLI".to_owned()];
        cells.extend((0..14).map(|i| format!("{i}.234.567,8")));
        let row = Row {
            cells: cells.clone(),
            total: true,
        };
        let mut end = 0.0;
        let mut written = Vec::new();
        for item in row_items(&row, 50.0)? {
            let Item::Text {
                at,
                height,
                right,
                text,
                ..
            } = item
            else {
                continue;
            };
            let width = text_width(&text, height, 700.0)?;
            let start = if right { at.0 - width } else { at.0 };
            assert!(start >= end, "{text} covers its neighbour");
            end = start + width;
            written.push(text);
        }
        assert_eq!(written, cells);
        assert!(end <= PAGE.0 - MARGIN + 1e-3);
        Ok(())
    }
}
