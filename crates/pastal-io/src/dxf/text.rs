//! Decodes the bytes of a file and the escapes inside its texts.

use std::borrow::Cow;

use encoding_rs::{Encoding as Decoder, WINDOWS_1254};

use super::{DxfError, Encoding, WarningKind};

pub(super) struct Decoded<'a> {
    pub text: Cow<'a, str>,
    pub encoding: Encoding,
    pub warning: Option<WarningKind>,
}

pub(super) fn decode(bytes: &[u8]) -> Result<Decoded<'_>, DxfError> {
    if bytes.starts_with(b"AutoCAD Binary DXF") {
        return Err(DxfError::Binary);
    }
    if let [b'A', b'C', b'1', b'0', a, b, ..] = bytes
        && a.is_ascii_digit()
        && b.is_ascii_digit()
    {
        return Err(DxfError::Dwg);
    }
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    if let Ok(text) = std::str::from_utf8(bytes) {
        return Ok(Decoded {
            text: text.into(),
            encoding: Encoding::Utf8,
            warning: None,
        });
    }
    let (decoder, encoding, warning) = match code_page(bytes) {
        Some(name) => match decoder(&name) {
            Some(decoder) => (decoder, Encoding::CodePage(decoder.name()), None),
            None => (
                WINDOWS_1254,
                Encoding::AssumedTurkish,
                Some(WarningKind::UnknownCodePage(name)),
            ),
        },
        None => (
            WINDOWS_1254,
            Encoding::AssumedTurkish,
            Some(WarningKind::AssumedCodePage),
        ),
    };
    let (text, _) = decoder.decode_without_bom_handling(bytes);
    Ok(Decoded {
        text,
        encoding,
        warning,
    })
}

/// The value of `$DWGCODEPAGE`, which has to be found before the text can be
/// decoded.
fn code_page(bytes: &[u8]) -> Option<String> {
    let mut lines = bytes.split(|b| *b == b'\n').map(<[u8]>::trim_ascii);
    lines.find(|line| *line == b"$DWGCODEPAGE")?;
    let value = lines.nth(1)?;
    Some(String::from_utf8_lossy(value).into_owned())
}

fn decoder(name: &str) -> Option<&'static Decoder> {
    let name = name.to_ascii_lowercase();
    let label = match name.strip_prefix("ansi_").unwrap_or(&name) {
        "932" => "shift_jis".to_owned(),
        "936" => "gbk".to_owned(),
        "949" => "euc-kr".to_owned(),
        "950" => "big5".to_owned(),
        page => format!("windows-{page}"),
    };
    Decoder::for_label(label.as_bytes())
}

/// Replaces `\U+00D6` by the character that it stands for.
pub(super) fn unescape(value: &str) -> String {
    let mut parts = value.split("\\U+");
    let mut out = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let character = part
            .get(..4)
            .and_then(|hex| u32::from_str_radix(hex, 16).ok())
            .and_then(char::from_u32);
        match (character, part.get(4..)) {
            (Some(character), Some(rest)) => {
                out.push(character);
                out.push_str(rest);
            }
            _ => {
                out.push_str("\\U+");
                out.push_str(part);
            }
        }
    }
    out
}

/// Splits the text of an `MTEXT` into lines and removes its formatting.
pub(super) fn plain_lines(value: &str) -> Vec<String> {
    let value = unescape(value);
    let mut lines = vec![String::new()];
    let mut chars = value.chars();
    let push = |lines: &mut Vec<String>, c: char| {
        if let Some(line) = lines.last_mut() {
            line.push(c);
        }
    };
    while let Some(c) = chars.next() {
        match c {
            '{' | '}' => {}
            '\\' => match chars.next() {
                Some('P') => lines.push(String::new()),
                Some('~') => push(&mut lines, ' '),
                Some(escaped @ ('\\' | '{' | '}')) => push(&mut lines, escaped),
                // Font, height, colour and similar codes run up to a semicolon.
                Some('A' | 'C' | 'c' | 'f' | 'F' | 'H' | 'Q' | 'T' | 'W' | 'p') => {
                    chars.by_ref().find(|c| *c == ';');
                }
                Some('L' | 'l' | 'O' | 'o' | 'K' | 'k') => {}
                Some(other) => {
                    push(&mut lines, '\\');
                    push(&mut lines, other);
                }
                None => push(&mut lines, '\\'),
            },
            c => push(&mut lines, c),
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turkish_code_page_is_read() -> Result<(), DxfError> {
        let named = decode(b"9\n$DWGCODEPAGE\n3\nANSI_1254\n1\n\xD6N \xDE\n")?;
        assert!(named.text.ends_with("ÖN Ş\n"));
        assert_eq!(named.encoding, Encoding::CodePage("windows-1254"));
        assert_eq!(named.warning, None);

        let silent = decode(b"1\n\xDEerit\n")?;
        assert_eq!(silent.text, "1\nŞerit\n");
        assert_eq!(silent.warning, Some(WarningKind::AssumedCodePage));
        Ok(())
    }

    #[test]
    fn escapes_are_replaced() {
        assert_eq!(unescape(r"\U+00D6N \U+12"), r"ÖN \U+12");
        assert_eq!(unescape(r"\U+ş123"), r"\U+ş123");
        assert_eq!(
            plain_lines(r"{\fArial|b0;Piece Name: Kol}\PQuantity: 1,1"),
            ["Piece Name: Kol", "Quantity: 1,1"]
        );
    }
}
