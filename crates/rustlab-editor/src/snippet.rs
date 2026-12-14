//! LSP numeric tab stops. Keep them outside the source and history. Snippets
//! requiring variable expansion or linked placeholders are not inserted.
use super::{Document, Selection};
use std::collections::BTreeMap;

pub(super) fn parse(raw: &str) -> Option<(String, Vec<Selection>)> {
    let mut text = String::new();
    let mut stops = BTreeMap::new();
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '$' => {
                let braced = chars.next_if_eq(&'{').is_some();
                let mut digits = String::new();
                while let Some(c) = chars.next_if(|c| c.is_ascii_digit()) {
                    digits.push(c);
                }
                let number = digits.parse::<u32>().ok()?;
                let start = text.chars().count();
                if braced {
                    if chars.next_if_eq(&':').is_some() {
                        loop {
                            match chars.next()? {
                                '}' => break,
                                '$' | '{' => return None,
                                '\\' => text.push(chars.next()?),
                                c => text.push(c),
                            }
                        }
                    } else if chars.next()? != '}' {
                        return None;
                    }
                }
                let stop = Selection::span(start..text.chars().count());
                if stops.insert(number, stop).is_some() {
                    return None;
                }
            }
            '\\' => text.push(chars.next()?),
            _ => text.push(ch),
        }
    }
    let final_stop = stops
        .remove(&0)
        .unwrap_or_else(|| Selection::at(text.chars().count()));
    let mut fields: Vec<_> = stops.into_values().collect();
    fields.push(final_stop);
    Some((text, fields))
}

/// Translate template coordinates to the document's indentation and line endings.
pub(super) fn place(
    body: &str,
    stops: &[Selection],
    source: &str,
    byte: usize,
) -> (String, Vec<Selection>) {
    let prefix = &source[..byte];
    let start = prefix.chars().count();
    let indent: String = prefix
        .rsplit('\n')
        .next()
        .unwrap_or("")
        .chars()
        .take_while(|c| matches!(c, ' ' | '\t'))
        .collect();
    let newline = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let next = format!("{newline}{indent}");
    let extra = next.chars().count() - 1;
    let absolute =
        |offset| start + offset + extra * body.chars().take(offset).filter(|c| *c == '\n').count();
    let fields = stops.iter().map(|s| s.map(absolute)).collect();
    (body.replace('\n', &next), fields)
}

pub(super) struct TabStops {
    fields: Vec<Selection>,
    active: usize,
    len: usize,
}

impl TabStops {
    pub fn new(fields: Vec<Selection>, len: usize) -> Self {
        Self {
            fields,
            active: 0,
            len,
        }
    }
    pub fn status(&self) -> String {
        format!(
            "   ·   Tab 下一项  {}/{}",
            self.active + 1,
            self.fields.len()
        )
    }
    pub fn sync(&mut self, doc: &Document) -> bool {
        if doc.cursors.len() != 1 {
            return false;
        }
        let next_len = doc.src.chars.len();
        let delta = next_len as isize - self.len as isize;
        let current = self.fields[self.active].range();
        let Some(end) = current.end.checked_add_signed(delta) else {
            return false;
        };
        let actual = doc.primary().range();
        if actual.start < current.start || actual.end > end {
            return false;
        }
        self.fields[self.active] = Selection::span(current.start..end);
        if delta != 0 {
            for (index, slot) in self.fields.iter_mut().enumerate() {
                if index != self.active && slot.range().start >= current.end {
                    *slot = slot.map(|pos| pos.saturating_add_signed(delta));
                }
            }
        }
        self.len = next_len;
        true
    }
    pub fn advance(&mut self, doc: &mut Document, back: bool) -> bool {
        if !self.sync(doc) {
            return false;
        }
        self.active = if back {
            self.active.saturating_sub(1)
        } else {
            self.active + 1
        };
        doc.select(self.fields[self.active]);
        self.active + 1 < self.fields.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buffer::Edit;
    #[test]
    fn placeholders_follow_unicode_edits_indent_and_crlf() {
        let raw = "for $1 in $2 {\n    $0\n}";
        let (body, fields) = parse(raw).unwrap();
        let source = "fn main() {\r\n    \r\n}";
        let byte = source.find("    ").unwrap() + 4;
        let (value, fields) = place(&body, &fields, source, byte);
        let mut code = source.to_owned();
        code.insert_str(byte, &value);
        let mut doc = Document::new(&code, true);
        doc.select(fields[0]);
        let mut stops = TabStops::new(fields, doc.src.chars.len());
        doc.edit(Edit::Text("任务"), 0.);
        assert!(stops.advance(&mut doc, false));
        doc.edit(Edit::Text("tasks"), 1.);
        assert!(stops.advance(&mut doc, true));
        assert_eq!(doc.selected(), "任务");
        assert!(stops.advance(&mut doc, false));
        assert_eq!(doc.selected(), "tasks");
        assert!(!stops.advance(&mut doc, false));
        doc.edit(Edit::Text("work();"), 2.);
        assert_eq!(
            doc.text,
            "fn main() {\r\n    for 任务 in tasks {\r\n        work();\r\n    }\r\n}"
        );
    }
    #[test]
    fn default_text_and_unsupported_transformations() {
        let (text, fields) = parse("let ${1:name} = $0;").unwrap();
        assert_eq!(text, "let name = ;");
        assert_eq!(fields[0].range(), 4..8);
        assert!(parse("$TM_FILENAME").is_none());
        assert!(parse("a $1 $1").is_none());
    }
}
