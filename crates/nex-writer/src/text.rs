//! Plain text.

use nex_core::{Result, fsx::decode_text};

use crate::model::{Node, WriterFile};
use crate::template::blank;

pub fn read_text(bytes: &[u8]) -> Result<WriterFile> {
    let mut file = blank()?;
    let text = decode_text(bytes);
    let text = text.strip_suffix('\n').unwrap_or(&text);
    file.doc.content = text
        .split('\n')
        .map(|line| {
            let line = line.strip_suffix('\r').unwrap_or(line);
            let mut paragraph = Node::new("paragraph");
            if !line.is_empty() {
                paragraph.content.push(Node::text(line));
            }
            paragraph
        })
        .collect();
    Ok(file)
}

pub fn write_text(file: &WriterFile) -> (Vec<u8>, Vec<String>) {
    let mut out = String::new();
    let mut rich = false;
    for block in &file.doc.content {
        match block.kind.as_str() {
            "table" => {
                rich = true;
                for row in &block.content {
                    let cells: Vec<String> = row
                        .content
                        .iter()
                        .map(|c| c.plain_text().replace('\n', " "))
                        .collect();
                    out.push_str(&cells.join("\t"));
                    out.push_str("\r\n");
                }
            }
            _ => {
                out.push_str(&block.plain_text().replace('\n', "\r\n"));
                out.push_str("\r\n");
            }
        }
        rich |= block.kind != "paragraph" || !block.attrs.is_empty();
        block.walk(&mut |n| rich |= !n.marks.is_empty() || n.kind == "image");
    }
    let warnings = if rich {
        vec![
            "Plain text keeps only the words. Formatting, images and page settings were not saved."
                .into(),
        ]
    } else {
        Vec::new()
    };
    (out.into_bytes(), warnings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_round_trips() {
        let file = read_text("a\r\n\r\nəlifba\n".as_bytes()).unwrap();
        assert_eq!(file.doc.content.len(), 3);
        let (bytes, warnings) = write_text(&file);
        assert_eq!(String::from_utf8(bytes).unwrap(), "a\r\n\r\nəlifba\r\n");
        assert!(warnings.is_empty());
    }
}
