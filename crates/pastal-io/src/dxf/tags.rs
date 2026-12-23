//! Splits DXF text into pairs of a group code and a value.

use super::DxfError;

/// A group code with its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Tag<'a> {
    pub code: i32,
    pub value: &'a str,
    /// Line of the value, counted from one.
    pub line: u32,
}

pub(super) struct Tags<'a> {
    lines: std::str::Lines<'a>,
    line: u32,
}

impl<'a> Tags<'a> {
    pub fn new(text: &'a str) -> Self {
        Self {
            lines: text.lines(),
            line: 0,
        }
    }

    pub fn line(&self) -> u32 {
        self.line
    }

    /// The next pair. Comments are left out. `None` also stands for a pair
    /// without a value at the end of a cut-off file.
    pub fn next(&mut self) -> Result<Option<Tag<'a>>, DxfError> {
        loop {
            let Some(code) = self.lines.next() else {
                return Ok(None);
            };
            self.line += 1;
            if code.trim().is_empty() && self.lines.clone().all(|l| l.trim().is_empty()) {
                return Ok(None);
            }
            let code = code
                .trim()
                .parse()
                .map_err(|_| DxfError::BadGroupCode { line: self.line })?;
            let Some(value) = self.lines.next() else {
                return Ok(None);
            };
            self.line += 1;
            if code != 999 {
                return Ok(Some(Tag {
                    code,
                    value,
                    line: self.line,
                }));
            }
        }
    }
}
