//! Sections, blocks and elements, without their meaning.

use super::{
    DxfError, MAX_ENTITIES,
    tags::{Tag, Tags},
};

/// A drawing element with all its values.
#[derive(Debug, Clone)]
pub(super) struct RawEntity<'a> {
    pub kind: &'a str,
    pub line: u32,
    pub tags: Vec<Tag<'a>>,
    /// The vertices of a `POLYLINE`.
    pub vertices: Vec<Vec<Tag<'a>>>,
}

impl<'a> RawEntity<'a> {
    /// The first value with this group code.
    pub fn value(&self, code: i32) -> Option<&'a str> {
        find(&self.tags, code).map(|t| t.value.trim())
    }

    pub fn layer(&self) -> &'a str {
        self.value(8).unwrap_or("0")
    }
}

pub(super) fn find<'a>(tags: &[Tag<'a>], code: i32) -> Option<Tag<'a>> {
    tags.iter().find(|t| t.code == code).copied()
}

#[derive(Debug, Clone)]
pub(super) struct RawBlock<'a> {
    pub name: &'a str,
    pub line: u32,
    pub entities: Vec<RawEntity<'a>>,
    /// Whether the end mark of the block was found.
    pub complete: bool,
}

#[derive(Debug, Default)]
pub(super) struct Document<'a> {
    /// The unit code from `$INSUNITS`.
    pub header_unit: Option<&'a str>,
    pub blocks: Vec<RawBlock<'a>>,
    /// Elements outside the blocks.
    pub entities: Vec<RawEntity<'a>>,
    pub unknown_sections: Vec<Tag<'a>>,
    /// The last line, if the end mark of the file is missing.
    pub truncated_at: Option<u32>,
}

const KNOWN_SECTIONS: [&str; 6] = [
    "TABLES",
    "CLASSES",
    "OBJECTS",
    "THUMBNAILIMAGE",
    "ACDSDATA",
    "HEADER",
];

pub(super) fn read(text: &str) -> Result<Document<'_>, DxfError> {
    let mut reader = Reader {
        tags: Tags::new(text),
        ahead: None,
        entities: 0,
    };
    let mut document = Document::default();
    match reader.next() {
        Ok(Some(tag)) if is(tag, 0, "SECTION") => reader.ahead = Some(tag),
        _ => return Err(DxfError::NotDxf),
    }
    loop {
        let Some(tag) = reader.next()? else {
            document.truncated_at = Some(reader.tags.line());
            return Ok(document);
        };
        if is(tag, 0, "EOF") {
            return Ok(document);
        }
        if !is(tag, 0, "SECTION") {
            continue;
        }
        let Some(name) = reader.next()? else {
            continue;
        };
        match name.value.trim() {
            "HEADER" => reader.header(&mut document)?,
            "BLOCKS" => reader.blocks(&mut document.blocks)?,
            "ENTITIES" => {
                reader.elements(&mut document.entities)?;
            }
            other if KNOWN_SECTIONS.contains(&other) => {}
            _ => document.unknown_sections.push(name),
        }
    }
}

fn is(tag: Tag<'_>, code: i32, value: &str) -> bool {
    tag.code == code && tag.value.trim() == value
}

struct Reader<'a> {
    tags: Tags<'a>,
    ahead: Option<Tag<'a>>,
    entities: usize,
}

impl<'a> Reader<'a> {
    fn next(&mut self) -> Result<Option<Tag<'a>>, DxfError> {
        match self.ahead.take() {
            Some(tag) => Ok(Some(tag)),
            None => self.tags.next(),
        }
    }

    /// The values up to the next element.
    fn values(&mut self) -> Result<Vec<Tag<'a>>, DxfError> {
        let mut values = Vec::new();
        while let Some(tag) = self.next()? {
            if tag.code == 0 {
                self.ahead = Some(tag);
                break;
            }
            values.push(tag);
        }
        Ok(values)
    }

    fn header(&mut self, document: &mut Document<'a>) -> Result<(), DxfError> {
        let values = self.values()?;
        for pair in values.windows(2) {
            if let [name, value] = pair
                && is(*name, 9, "$INSUNITS")
            {
                document.header_unit = Some(value.value.trim());
            }
        }
        Ok(())
    }

    fn blocks(&mut self, blocks: &mut Vec<RawBlock<'a>>) -> Result<(), DxfError> {
        while let Some(tag) = self.next()? {
            match tag.value.trim() {
                "BLOCK" if tag.code == 0 => {
                    let values = self.values()?;
                    let mut entities = Vec::new();
                    let complete = self.elements(&mut entities)?;
                    blocks.push(RawBlock {
                        name: find(&values, 2).map_or("", |t| t.value.trim()),
                        line: tag.line,
                        entities,
                        complete,
                    });
                }
                "ENDSEC" | "SECTION" | "EOF" if tag.code == 0 => {
                    self.ahead = Some(tag);
                    return Ok(());
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Reads elements up to the end of the block or section. Returns whether
    /// that end was found.
    fn elements(&mut self, entities: &mut Vec<RawEntity<'a>>) -> Result<bool, DxfError> {
        let mut open_polyline = false;
        while let Some(tag) = self.next()? {
            let kind = tag.value.trim();
            match kind {
                "ENDBLK" => return Ok(true),
                "ENDSEC" | "SECTION" | "EOF" | "BLOCK" => {
                    self.ahead = Some(tag);
                    return Ok(kind == "ENDSEC");
                }
                _ => {}
            }
            self.entities += 1;
            if self.entities > MAX_ENTITIES {
                return Err(DxfError::TooLarge);
            }
            let tags = self.values()?;
            match (kind, entities.last_mut()) {
                ("VERTEX", Some(polyline)) if open_polyline => polyline.vertices.push(tags),
                ("SEQEND", _) => open_polyline = false,
                _ => {
                    open_polyline = kind == "POLYLINE";
                    entities.push(RawEntity {
                        kind,
                        line: tag.line,
                        tags,
                        vertices: Vec::new(),
                    });
                }
            }
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    const SHIRT: &str = include_str!("../../../../fixtures/dxf/shirt-five-sizes.dxf");

    /// The `dxf` crate is a separate implementation. Both have to find the same
    /// blocks with the same number of elements on the same layers.
    #[test]
    fn another_reader_finds_the_same_elements() -> Result<(), Box<dyn std::error::Error>> {
        let ours = read(SHIRT)?;
        let theirs = dxf::Drawing::load(&mut Cursor::new(SHIRT.as_bytes()))?;
        let summary = |layers: Vec<String>, vertices: usize, name: &str| {
            format!("{name}: {vertices} vertices, {}", layers.join(" "))
        };
        let a: Vec<_> = ours
            .blocks
            .iter()
            .map(|b| {
                let layers = b.entities.iter().map(|e| e.layer().to_owned()).collect();
                let vertices = b.entities.iter().map(|e| e.vertices.len()).sum();
                summary(layers, vertices, b.name)
            })
            .collect();
        let b: Vec<_> = theirs
            .blocks()
            .map(|b| {
                let layers = b.entities.iter().map(|e| e.common.layer.clone()).collect();
                let vertices = b
                    .entities
                    .iter()
                    .map(|e| match &e.specific {
                        dxf::entities::EntityType::Polyline(p) => p.vertices().count(),
                        _ => 0,
                    })
                    .sum();
                summary(layers, vertices, &b.name)
            })
            .collect();
        assert_eq!(a.len(), 40);
        assert_eq!(a, b);
        assert_eq!(ours.entities.len(), theirs.entities().count());
        assert_eq!(ours.truncated_at, None);
        Ok(())
    }
}
