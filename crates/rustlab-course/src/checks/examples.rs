use super::{Case, CheckSet};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub enum Assessment {
    Bytes,
    Draft,
    Enqueue,
    Duplicate,
    Urgent,
    Emphasize,
    Clear,
    Category,
    Longer,
    Normalize,
    NewTask,
    Finish,
    Describe,
    Lookup,
    Rank,
    Display,
    Add,
    Count,
    Unique,
    Apply,
    Archive,
    Processed,
    Body,
}

fn text(input: &str) -> String {
    if input.is_empty() || input.trim() != input {
        format!("{input:?}")
    } else {
        input.into()
    }
}

fn titles(function: &'static str, examples: &[(&str, bool, &'static str)]) -> CheckSet {
    CheckSet::new(
        function,
        "fn(&str) -> bool",
        examples.iter().map(|&(value, expected, prompt)| {
            Case::new(text(value), "&title", expected, prompt)
                .prepare(format!("let title = String::from({value:?});"))
        }),
    )
}

fn change(
    function: &'static str,
    examples: &[(&str, usize, &str)],
    prompt: &'static str,
    check_length: &'static str,
    check_title: &'static str,
) -> CheckSet {
    CheckSet::new(
        function,
        "fn(&mut String) -> usize",
        examples.iter().map(|&(value, len, after)| {
            let mut case = Case::new(text(value), "&mut title", len, prompt)
                .prepare(format!("let mut title = String::from({value:?});"))
                .also("修改后", "title", after);
            case.fields[0].hint = Some(check_length);
            case.fields[1].hint = Some(check_title);
            case
        }),
    )
}

fn slice(function: &'static str, examples: &[(&str, &str)], prompt: &'static str) -> CheckSet {
    CheckSet::new(
        function,
        "fn(&str) -> &str",
        examples.iter().map(|&(value, expected)| {
            Case::new(text(value), "&title", expected, prompt)
                .prepare(format!("let title = String::from({value:?});"))
        }),
    )
}

impl Assessment {
    pub(crate) fn build(self) -> CheckSet {
        use Assessment::*;
        match self {
            Bytes => CheckSet::new(
                "bytes",
                "fn(&str) -> usize",
                [("学习", 6), ("Rust", 4), ("", 0), ("A🦀", 5)].map(|(s, n)| {
                    Case::new(
                        text(s),
                        format!("{s:?}"),
                        n,
                        "比较 UTF-8 的字节数和字符数。",
                    )
                }),
            ),
            Draft => CheckSet::new(
                "draft",
                "fn(&str) -> String",
                ["午餐", "A", ""].map(|s| {
                    Case::new(
                        text(s),
                        format!("{s:?}"),
                        format!("草稿：{s}"),
                        "前缀用中文冒号，空标题也要保留前缀。",
                    )
                }),
            ),
            Enqueue => CheckSet::new(
                "enqueue",
                "fn(String) -> Vec<String>",
                ["日报", "", "A"].map(|s| {
                    Case::new(
                        text(s),
                        format!("String::from({s:?})"),
                        [s],
                        "无论标题是否为空，列表都应保留这一条。",
                    )
                }),
            ),
            Duplicate => CheckSet::new(
                "duplicate",
                "fn(String) -> (String, String)",
                ["A", "B", "学习", ""].map(|s| {
                    Case::new(
                        text(s),
                        format!("String::from({s:?})"),
                        s,
                        "核对原文和副本，后缀前有一个空格。",
                    )
                    .inspect("原文", "actual.0")
                    .also("副本", "actual.1", format!("{s} 副本"))
                }),
            ),
            Urgent => titles(
                "is_urgent",
                &[
                    (
                        "[紧急] 修复问题",
                        true,
                        "标题开头就是 [紧急]，为什么没有被识别？",
                    ),
                    ("今天[紧急]", false, "这条标题包含 [紧急]，但标记在开头吗？"),
                    ("", false, "空标题没有标签，应该返回 false。"),
                    ("学习 Rust", false, "普通任务没有 [紧急] 标记。"),
                ],
            ),
            Archive => titles(
                "is_archived",
                &[
                    ("日报[归档]", true, "检查标题末尾的归档标签。"),
                    ("清单[归档]草稿", false, "标签后还有文字，这算归档吗？"),
                    ("", false, "空标题没有标签。"),
                    ("[归档] 操作指南", false, "标签在开头，标题以它结尾吗？"),
                    ("[归档]", true, "标题只有标签，也满足结尾条件。"),
                ],
            ),
            Emphasize => change(
                "emphasize",
                &[("Hi", 3, "Hi!"), ("", 1, "!"), ("学习", 7, "学习!")],
                "加上 ! 后，再取新标题的字节数。",
                "这个标题改对了。返回的是追加后的字节数吗？",
                "这个长度算对了。检查是否在原字符串末尾追加了英文感叹号。",
            ),
            Clear => change(
                "clear_title",
                &[("Rust", 4, ""), ("A", 1, ""), ("学习", 6, ""), ("", 0, "")],
                "检查清空前的字节数，以及调用后标题是否为空。",
                "标题已清空。清空之前，能不能只把长度保存下来？",
                "字节数对了。检查传入的原字符串是否真的被清空。",
            ),
            Processed => change(
                "mark_processed",
                &[
                    ("学习", 6, "已处理"),
                    ("Rust", 4, "已处理"),
                    ("", 0, "已处理"),
                ],
                "返回旧标题的字节数，同时把原字符串替换为「已处理」。",
                "标题改对了。返回的是替换之前的字节数吗？",
                "字节数对了。检查原字符串是否已经替换成「已处理」。",
            ),
            Category => slice(
                "category",
                &[
                    ("工作:邮件", "工作"),
                    ("学习", "学习"),
                    (":回复", ""),
                    ("A:B:C", "A"),
                    ("", ""),
                ],
                "找第一个英文冒号，借用它前面的部分。没有冒号时返回全文。",
            ),
            Body => slice(
                "body",
                &[
                    ("工作:邮件:回复", "邮件:回复"),
                    ("工作:", ""),
                    ("工作：邮件", "工作：邮件"),
                    ("学习", "学习"),
                    (":中文", "中文"),
                    ("", ""),
                ],
                "只按第一个英文冒号分开，正文中的其他冒号要保留。",
            ),
            Longer => CheckSet::new(
                "longer",
                "for<'a> fn(&'a str, &'a str) -> &'a str",
                [
                    ("rust", "go", "rust"),
                    ("a", "b", "a"),
                    ("a", "bc", "bc"),
                    ("中", "ab", "中"),
                ]
                .map(|(a, b, expected)| {
                    Case::new(
                        format!("{a} / {b}"),
                        format!("{a:?}, {b:?}"),
                        expected,
                        "按字节数比较，长度相同时选第一个。",
                    )
                }),
            ),
            Normalize => CheckSet::new(
                "normalize",
                "fn(&str) -> Option<&str>",
                [
                    (" 练习 ", Some("练习")),
                    ("  \t", None),
                    ("", None),
                    (" A B ", Some("A B")),
                ]
                .map(|(s, expected)| {
                    Case::new(
                        text(s),
                        format!("{s:?}"),
                        expected,
                        "去掉两端空白后再判断是否为空，保留中间的空格。",
                    )
                }),
            ),
            NewTask => CheckSet::new(
                "new_task",
                "fn(&str) -> Task",
                ["跑步", "A", ""].map(|s| {
                    Case::new(text(s), format!("{s:?}"), s, "检查新任务的标题和完成状态。")
                        .inspect("标题", "actual.title")
                        .also("已完成", "actual.done", false)
                }),
            ),
            Finish => CheckSet::new(
                "finish_task",
                "fn(&mut Task) -> bool",
                [false, true].map(|done| {
                    Case::new(
                        format!("done = {done}"),
                        "&mut task",
                        true,
                        "既要返回新状态，也要修改原任务。",
                    )
                    .prepare(format!("let mut task = Task::new(); task.done = {done};"))
                    .also("修改后", "task.done", true)
                }),
            ),
            Describe => CheckSet::new(
                "describe",
                "fn(State) -> &'static str",
                [("Todo", "待办"), ("Doing", "进行中"), ("Done", "完成")].map(|(state, name)| {
                    Case::new(
                        state,
                        format!("State::{state}"),
                        name,
                        "检查枚举分支对应的中文名称。",
                    )
                }),
            ),
            Lookup => CheckSet::new(
                "lookup",
                "for<'a> fn(&[&'a str], usize) -> Option<&'a str>",
                [
                    Case::new(
                        "[A, B] · 1",
                        r#"&["A","B"], 1"#,
                        Some("B"),
                        "下标从 0 开始。",
                    ),
                    Case::new(
                        "[A, B] · 0",
                        r#"&["A","B"], 0"#,
                        Some("A"),
                        "第一个元素的下标是 0。",
                    ),
                    Case::new("[] · 0", "&[], 0", None::<&str>, "空列表查询应返回 None。"),
                    Case::new(
                        "[A] · 1",
                        r#"&["A"], 1"#,
                        None::<&str>,
                        "下标等于长度时已越界。",
                    ),
                ],
            ),
            Rank => CheckSet::new(
                "rank",
                "fn(u8) -> &'static str",
                [(0, "低"), (1, "中"), (3, "中"), (4, "高"), (255, "高")].map(|(p, name)| {
                    Case::new(
                        p.to_string(),
                        p.to_string(),
                        name,
                        "检查区间两端，1 和 3 都属于中等优先级。",
                    )
                }),
            ),
            Display => CheckSet::new(
                "display",
                "fn(Option<&str>) -> &str",
                [(Some(" A "), "A"), (None, "未找到"), (Some("  "), "")].map(|(s, value)| {
                    Case::new(
                        format!("{s:?}"),
                        format!("{s:?}"),
                        value,
                        "区分不存在和去除空白后为空的标题。",
                    )
                }),
            ),
            Add => CheckSet::new(
                "add",
                "fn(&mut Vec<u32>, u32) -> usize",
                [
                    (vec![1], 2, vec![1, 2]),
                    (vec![1], 1, vec![1]),
                    (vec![], 7, vec![7]),
                ]
                .map(|(before, id, after)| {
                    Case::new(
                        format!("{before:?} + {id}"),
                        format!("&mut list, {id}"),
                        after.len(),
                        "不能重复添加。检查返回长度和列表内容。",
                    )
                    .prepare(format!("let mut list = vec!{before:?};"))
                    .also("修改后", "list", after)
                }),
            ),
            Count => CheckSet::new(
                "count",
                "fn(&[&str], &str) -> usize",
                [
                    Case::new(
                        "[家, 家, 公司] · 家",
                        r#"&["家","家","公司"], "家""#,
                        2,
                        "同一分类可能出现多次。",
                    ),
                    Case::new(
                        "[家, 公司, 公司] · 公司",
                        r#"&["家","公司","公司"], "公司""#,
                        2,
                        "根据传入的分类名统计，不固定查找某个分类。",
                    ),
                    Case::new("[] · 家", r#"&[], "家""#, 0, "空列表中没有匹配的分类。"),
                    Case::new(
                        "[公司] · 家",
                        r#"&["公司"], "家""#,
                        0,
                        "分类不存在时返回 0。",
                    ),
                ],
            ),
            Unique => CheckSet::new(
                "unique",
                "fn(&[&str]) -> usize",
                [
                    Case::new("[a, b, a]", r#"&["a","b","a"]"#, 2, "重复的标签只计一次。"),
                    Case::new("[]", "&[]", 0, "空列表中没有标签。"),
                    Case::new("[家, 家]", r#"&["家","家"]"#, 1, "完全相同的标签只计一次。"),
                ],
            ),
            Apply => command_cases(),
        }
    }
}

fn command_cases() -> CheckSet {
    let cases = [
        (
            "空清单 · 添加 A",
            "vec![]",
            r#"Command::Add("A".into())"#,
            vec![("A", false)],
        ),
        (
            "A 待办 · 添加 B",
            r#"vec![("A".into(),false)]"#,
            r#"Command::Add("B".into())"#,
            vec![("A", false), ("B", false)],
        ),
        (
            "A、B 待办 · 完成 1",
            r#"vec![("A".into(),false),("B".into(),false)]"#,
            "Command::Finish(1)",
            vec![("A", false), ("B", true)],
        ),
        (
            "A、B 待办 · 删除 1",
            r#"vec![("A".into(),false),("B".into(),false)]"#,
            "Command::Delete(1)",
            vec![("A", false)],
        ),
        (
            "A 待办 · 完成 0",
            r#"vec![("A".into(), false)]"#,
            "Command::Finish(0)",
            vec![("A", true)],
        ),
        (
            "A 待办 · 完成 3",
            r#"vec![("A".into(), false)]"#,
            "Command::Finish(3)",
            vec![("A", false)],
        ),
        (
            "A 已完成 · 删除 2",
            r#"vec![("A".into(), true)]"#,
            "Command::Delete(2)",
            vec![("A", true)],
        ),
        (
            "A 已完成 · 删除 0",
            r#"vec![("A".into(), true)]"#,
            "Command::Delete(0)",
            vec![],
        ),
    ];
    CheckSet::new(
        "apply",
        "fn(&mut Vec<(String, bool)>, Command) -> usize",
        cases.map(|(command, initial, args, after)| {
            let mut case = Case::new(
                command,
                format!("&mut tasks, {args}"),
                after.len(),
                "核对返回长度和修改后的任务清单，越界操作不能改变原列表。",
            )
            .prepare(format!("let mut tasks: Vec<(String,bool)> = {initial};"))
            .also(
                "清单",
                "tasks.iter().map(|(t,d)| (t.as_str(),*d)).collect::<Vec<_>>()",
                &after,
            );
            if after.is_empty() {
                case.fields[1].compare_to = Some("Vec::<(&str, bool)>::new()");
            }
            case
        }),
    )
}
