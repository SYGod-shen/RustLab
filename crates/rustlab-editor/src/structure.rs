//! Source coordinates are Unicode scalar indices. Folding is a display-only
//! projection. Neither a placeholder nor a partial document is ever saved.
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn word(c: char) -> bool {
    c == '_' || unicode_ident::is_xid_continue(c)
}

#[derive(Default)]
pub(crate) struct Source {
    pub chars: Vec<char>,
    pub starts: Vec<usize>,
    pub pairs: BTreeMap<usize, usize>,
    pub blocks: BTreeMap<usize, usize>,
    // A position between two characters can be inside a literal or a comment.
    protected: Vec<bool>,
}

impl Source {
    pub fn parse(text: &str, rust: bool) -> Self {
        let chars: Vec<_> = text.chars().collect();
        let n = chars.len();
        let mut starts = vec![0];
        starts.extend(
            chars
                .iter()
                .enumerate()
                .filter_map(|(i, c)| (*c == '\n').then_some(i + 1)),
        );
        let mut result = Self {
            chars,
            starts,
            protected: vec![false; n + 1],
            ..Default::default()
        };
        let chars = &result.chars;
        let mut stack = Vec::<(char, usize)>::new();
        let mut i = 0;
        while i < n {
            if let Some((end, closed)) = literal(chars, i, rust) {
                result.protected[i + 1..end + usize::from(!closed)].fill(true);
                i = end;
                continue;
            }
            let ch = chars[i];
            if "([{".contains(ch) {
                stack.push((ch, i));
            } else if let Some(&(open, start)) = stack.last()
                && closing(open) == Some(ch)
            {
                stack.pop();
                result.pairs.insert(i, start);
                result.pairs.insert(start, i);
                let first = result.row(start);
                let last = result.row(i);
                if last > first + 1 {
                    result.blocks.insert(first, last);
                }
            }
            i += 1;
        }
        result
    }
    pub fn plain(&self, index: usize) -> bool {
        !self.protected.get(index).copied().unwrap_or(false)
    }
    pub fn row(&self, index: usize) -> usize {
        self.starts
            .partition_point(|start| *start <= index)
            .saturating_sub(1)
    }
    pub fn position(&self, index: usize) -> (usize, usize) {
        let r = self.row(index);
        (r, index - self.starts.get(r).copied().unwrap_or(0))
    }
    pub fn end(&self, row: usize) -> usize {
        let n = self.starts.get(row + 1).map_or(self.chars.len(), |n| n - 1);
        if n > 0 && self.chars[n - 1] == '\r' {
            n - 1
        } else {
            n
        }
    }
    pub fn at(&self, row: usize, col: usize) -> usize {
        self.starts.get(row).map_or(self.chars.len(), |start| {
            start.saturating_add(col).min(self.end(row))
        })
    }
    pub fn indent(&self, row: usize) -> usize {
        self.chars[self.starts[row]..self.end(row)]
            .iter()
            .take_while(|c| matches!(c, ' ' | '\t'))
            .count()
    }
    pub fn word_at(&self, pos: usize) -> std::ops::Range<usize> {
        let mut start = pos.min(self.chars.len());
        let mut end = start;
        while start > 0 && word(self.chars[start - 1]) {
            start -= 1;
        }
        while end < self.chars.len() && word(self.chars[end]) {
            end += 1;
        }
        start..end
    }
    pub fn bracket(&self, caret: usize) -> Option<(usize, usize)> {
        [caret, caret.saturating_sub(1)]
            .into_iter()
            .find_map(|a| self.pairs.get(&a).map(|&b| (a, b)))
    }
    pub fn newline(&self) -> &'static str {
        if self
            .starts
            .get(1)
            .is_some_and(|n| *n > 1 && self.chars[n - 2] == '\r')
        {
            "\r\n"
        } else {
            "\n"
        }
    }
}

pub(crate) fn closing(c: char) -> Option<char> {
    match c {
        '(' => Some(')'),
        '[' => Some(']'),
        '{' => Some('}'),
        _ => None,
    }
}

// Recognize nested block comments, raw strings, escapes and character literals.
// A Rust lifetime or loop label must not consume the following braces.
fn literal(c: &[char], i: usize, rust: bool) -> Option<(usize, bool)> {
    let n = c.len();
    let next = c.get(i + 1);
    if (rust && c[i] == '/' && next == Some(&'/')) || (!rust && c[i] == '#') {
        return Some((
            c[i..]
                .iter()
                .position(|ch| *ch == '\n')
                .map_or(n, |k| i + k),
            false,
        ));
    }
    if rust && c[i] == '/' && next == Some(&'*') {
        let mut depth = 1;
        let mut j = i + 2;
        while j + 1 < n {
            match (c[j], c[j + 1]) {
                ('/', '*') => {
                    depth += 1;
                    j += 2;
                }
                ('*', '/') => {
                    depth -= 1;
                    j += 2;
                    if depth == 0 {
                        return Some((j, true));
                    }
                }
                _ => j += 1,
            }
        }
        return Some((n, false));
    }
    if rust && c[i] == 'r' {
        let mut j = i + 1;
        while c.get(j) == Some(&'#') {
            j += 1;
        }
        if c.get(j) == Some(&'"') {
            let marks = j - i - 1;
            j += 1;
            while j < n {
                if c[j] == '"' && j + marks < n && c[j + 1..j + 1 + marks].iter().all(|v| *v == '#')
                {
                    return Some((j + marks + 1, true));
                }
                j += 1;
            }
            return Some((n, false));
        }
    }
    if c[i] == '\'' && rust && next != Some(&'\\') && c.get(i + 2) != Some(&'\'') {
        return None;
    }
    if matches!(c[i], '"' | '\'') {
        let mut j = i + 1;
        while j < n {
            if c[j] == c[i] {
                return Some((j + 1, true));
            }
            if c[j] == '\\' && (rust || c[i] == '"') {
                j += 1;
            }
            j += 1;
        }
        return Some((n, false));
    }
    None
}

#[derive(Default)]
pub(crate) struct Projection {
    pub text: String,
    rows: Vec<(usize, usize)>, // (source row, displayed character offset)
}

impl Projection {
    pub fn build(src: &Source, folded: &BTreeSet<usize>) -> Self {
        let mut view = Self::default();
        let mut row = 0;
        let mut display = 0;
        while row < src.starts.len() {
            let begin = src.starts[row];
            let end = src.starts.get(row + 1).copied().unwrap_or(src.chars.len());
            view.rows.push((row, display));
            view.text.extend(&src.chars[begin..end]);
            display += end - begin;
            row = if folded.contains(&row) {
                src.blocks.get(&row).copied().unwrap_or(row + 1)
            } else {
                row + 1
            };
        }
        view
    }
    pub fn source_row(&self, row: usize) -> usize {
        self.rows.get(row).map_or(row, |r| r.0)
    }
    pub fn to_view(&self, src: &Source, index: usize) -> usize {
        if self.rows.is_empty() {
            return index;
        }
        let (row, col) = src.position(index);
        let visible = self
            .rows
            .partition_point(|(r, _)| *r <= row)
            .saturating_sub(1);
        let (base, start) = self.rows[visible];
        start
            + if base == row {
                col
            } else {
                src.end(base) - src.starts[base]
            }
    }
    pub fn to_source(&self, src: &Source, index: usize) -> usize {
        if self.rows.is_empty() {
            return index;
        }
        let visible = self
            .rows
            .partition_point(|(_, offset)| *offset <= index)
            .saturating_sub(1);
        let (row, start) = self.rows[visible];
        src.at(row, index - start)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ignores_literals_lifetimes_and_nested_comments() {
        let code = "fn take<'a>(v: &'a str) {\n    /* } /* { */ } */ let c = '}';\n    let raw = r##\" } \" { \"##; // }\n    if true {\n        call(\"}\\\"\");\n    }\n}\n";
        let s = Source::parse(code, true);
        assert_eq!(s.blocks, BTreeMap::from([(0, 6), (3, 5)]));
        assert!(!s.plain(s.at(1, 9)));
        assert!(s.plain(s.at(3, 4)));
    }
    #[test]
    fn folded_offsets_round_trip_unicode_and_crlf() {
        let s = Source::parse("fn x() {\r\n  隐藏();\r\n}\r\n代码🦀\r\n", true);
        let v = Projection::build(&s, &BTreeSet::from([0]));
        assert_eq!(v.text, "fn x() {\r\n}\r\n代码🦀\r\n");
        for row in [0, 2, 3, 4] {
            for at in s.starts[row]..=s.end(row) {
                assert_eq!(v.to_source(&s, v.to_view(&s, at)), at);
            }
        }
        assert_eq!(s.newline(), "\r\n");
    }
}
