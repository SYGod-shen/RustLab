//! Semantic matching and the deliberately limited offline path.
//! Member lists come exclusively from rust-analyzer.
use super::{
    lsp::Completion,
    structure::{Source, word},
};
use std::collections::BTreeSet;

pub(super) const KEYWORDS: &[(&str, &str)] = &[
    ("fn", "定义函数"),
    ("let", "绑定变量"),
    ("mut", "允许修改"),
    ("impl", "为类型实现方法或 trait"),
    ("struct", "声明结构体"),
    ("enum", "声明枚举"),
    ("match", "匹配模式"),
    ("if", "按条件执行"),
    ("else", "未满足条件时执行"),
    ("for", "遍历迭代器"),
    ("in", "指定遍历范围"),
    ("loop", "循环执行"),
    ("while", "条件循环"),
    ("break", "结束循环"),
    ("continue", "进入下一轮循环"),
    ("move", "按值捕获闭包环境"),
    ("return", "从函数返回"),
    ("pub", "设置可见性"),
    ("use", "引入路径"),
    ("mod", "声明模块"),
    ("trait", "声明共享行为"),
    ("type", "声明类型别名"),
    ("const", "声明常量"),
    ("static", "声明静态项"),
    ("async", "声明异步函数或代码块"),
    ("await", "等待 Future 完成"),
    ("where", "声明约束"),
    ("self", "方法接收者或当前模块"),
    ("Self", "当前实现的类型"),
    ("true", "布尔真值"),
    ("false", "布尔假值"),
];

const PRELUDE: &str = include_str!(concat!(env!("OUT_DIR"), "/prelude.txt"));

/// Identifier immediately to the left of the caret (the right half is
/// deliberately excluded when completing in the middle of an existing word).
pub(super) fn typed(prefix: &str) -> &str {
    &prefix[prefix.trim_end_matches(word).len()..]
}

pub(super) fn member_access(prefix: &str) -> bool {
    let before = prefix.trim_end_matches(word).trim_end();
    before.ends_with('.') && !before.ends_with("..")
}

pub(super) fn may_suggest(src: &Source, caret: usize, prefix: &str) -> bool {
    if !src.plain(caret) {
        return false;
    }
    let token = typed(prefix);
    let Some(first) = token.chars().next() else {
        return prefix.ends_with("::")
            || prefix.ends_with('.')
                && !prefix.ends_with("..")
                && !typed(&prefix[..prefix.len() - 1]).starts_with(|c: char| c.is_ascii_digit());
    };
    let before = &prefix[..prefix.len() - token.len()];
    (first == '_' || unicode_ident::is_xid_start(first))
        && !before.ends_with('\'')
        && src.plain(caret.saturating_sub(token.chars().count()))
}

/// Exact-case prefix, case-insensitive prefix, then Rust-style initials
/// (e.g. "ttl" for task_title_len or "TF" for TaskFlow).
pub(super) fn rank(label: &str, token: &str) -> Option<u8> {
    if label.starts_with(token) {
        return Some(0);
    }
    if label
        .get(..token.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(token))
    {
        return Some(1);
    }
    let mut hit = |_| {};
    segment_match(label, token, &mut hit).then_some(2)
}

// Match consecutive prefixes at word boundaries. For example, "reT" and
// "rt" match rename_title. The popup highlights the very same positions.
pub(super) fn segment_match(label: &str, token: &str, mut hit: impl FnMut(usize)) -> bool {
    if token.len() < 2 || !token.is_ascii() {
        return false;
    }
    let mut input = token.bytes().peekable();
    let mut boundary = true;
    let mut contiguous = false;
    for (at, c) in label.char_indices() {
        if (contiguous || boundary || c.is_ascii_uppercase())
            && input
                .next_if(|want| c.eq_ignore_ascii_case(&char::from(*want)))
                .is_some()
        {
            hit(at);
            if input.peek().is_none() {
                return true;
            }
            contiguous = true;
        } else {
            contiguous = false;
        }
        boundary = c == '_';
    }
    false
}

// During indexing, use named declarations from this file. Skip the contents
// of sibling blocks and bindings declared later. Never infer a receiver from
// its spelling or fabricate members from unrelated usages.
fn declarations(src: &Source, caret: usize, mut add: impl FnMut(&str, &str)) {
    let current = src.word_at(caret);
    let mut pending = None;
    let mut i = 0;
    while i < src.chars.len() {
        let c = src.chars[i];
        if !src.plain(i) {
            i += 1;
            continue;
        }
        if c == '{' {
            pending = None;
            if let Some(&end) = src.pairs.get(&i)
                && !(i < caret && caret <= end)
            {
                i = end + 1;
                continue;
            }
        }
        if !word(c) {
            if !c.is_whitespace() {
                pending = None;
            }
            i += 1;
            continue;
        }
        let start = i;
        while i < src.chars.len() && word(src.chars[i]) {
            i += 1;
        }
        if start == current.start {
            pending = None;
            continue;
        }
        let token: String = src.chars[start..i].iter().collect();
        pending = match token.as_str() {
            "let" if i < caret => Some("变量"),
            "mut" | "ref" => pending,
            "fn" => Some("函数"),
            "struct" | "enum" | "trait" | "type" | "union" => Some("类型"),
            "const" | "static" => Some("常量"),
            "mod" => Some("模块"),
            _ => {
                if let Some(kind) = pending
                    && token != "_"
                {
                    add(&token, kind);
                }
                None
            }
        };
    }
}

pub(super) fn local_items(
    src: &Source,
    caret: usize,
    prefix: &str,
    manual: bool,
) -> Vec<Completion> {
    let token = typed(prefix);
    let before = prefix[..prefix.len() - token.len()].trim_end();
    if before.ends_with('.') || before.ends_with("::") || !src.plain(caret) {
        return vec![];
    }
    let mut items = Vec::new();
    let mut seen = BTreeSet::new();
    let mut add = |name: &str, kind: &str, info: &str| {
        if (manual || name != token)
            && let Some(score) = rank(name, token)
            && seen.insert(name.to_owned())
        {
            items.push((score, Completion::local(name, kind, info)));
        }
    };
    declarations(src, caret, |name, kind| add(name, kind, "当前文件"));
    for &(name, help) in KEYWORDS {
        add(name, "关键字", help);
    }
    for name in PRELUDE.lines() {
        add(
            name,
            if name.ends_with('!') { "宏" } else { "类型" },
            "标准库预导入",
        );
    }
    items.sort_by_key(|(score, _)| *score);
    items.into_iter().take(48).map(|(_, item)| item).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn labels(code: &str) -> Vec<String> {
        let source = Source::parse(code, true);
        local_items(&source, source.chars.len(), code, false)
            .into_iter()
            .map(|v| v.label)
            .collect()
    }
    #[test]
    fn only_the_analyzer_can_supply_members_or_paths() {
        assert!(labels("let name=String::new(); name.pu").is_empty());
        assert!(labels("String::fr").is_empty());
        assert!(labels("std::co").is_empty());
        assert_eq!(labels("let 任务名称=3;\n// 任务说明\n任务"), ["任务名称"]);
        assert_eq!(
            labels("fn another(){let task_private=1;}\nfn inspect(){let task_local=2; task_"),
            ["task_local"]
        );
    }
    #[test]
    fn prefix_and_initials_have_distinct_priorities() {
        assert_eq!(rank("task_title", "ta"), Some(0));
        assert_eq!(rank("TaskTitle", "ta"), Some(1));
        assert_eq!(rank("TaskTitle", "TT"), Some(2));
        assert_eq!(rank("task_title_len", "ttl"), Some(2));
        assert_eq!(rank("rename_title", "reT"), Some(2));
        assert_eq!(rank("HashMap", "HaM"), Some(2));
        assert_eq!(rank("title", "xy"), None);
    }

    #[test]
    fn macros_prepare_arguments_without_duplicating_existing_delimiters() {
        for (original, expected) in [
            ("pri", "println!()"),
            ("pri!()", "println!()"),
            ("pri(1)", "println!(1)"),
        ] {
            let mut text = original.to_owned();
            Completion::local("println!", "宏", "")
                .apply(&mut text, 3)
                .unwrap();
            assert_eq!(text, expected);
        }
        let mut text = String::from("ve");
        let caret = Completion::local("vec!", "宏", "")
            .apply(&mut text, 2)
            .unwrap();
        assert_eq!((text.as_str(), caret[0].caret), ("vec![]", 5));
    }
}
