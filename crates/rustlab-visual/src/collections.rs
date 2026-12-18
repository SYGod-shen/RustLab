use crate::lesson::{Frame, Lesson};

pub(super) const VECTOR: Lesson = Lesson {
    title: "Vec",
    course: (4, 7),
    question: "哪次 push 会让容量增长？pop 会立即归还空间吗？",
    lines: &[
        "let mut v = Vec::with_capacity(2);",
        "v.push(1);",
        "v.push(2);",
        "let old = v.capacity();",
        "v.push(3);",
        "assert!(v.capacity() > old);",
        "v.pop();",
        r#"println!("{v:?}");"#,
    ],
    tracks: ["元素", "len", "capacity"],
    frames: &[
        Frame(
            1,
            ["[]", "0", "2"],
            "本次预留两个位置，还没有初始化任何元素。",
        ),
        Frame(2, ["[1]", "1", "2"], "写入第一个位置，还能再放一个。"),
        Frame(
            3,
            ["[1, 2]", "2", "2"],
            "长度等于容量。下一次追加需要更多空间。",
        ),
        Frame(
            5,
            ["[1, 2, 3]", "3", "> 2"],
            "容量已增长，原元素仍按顺序保存。增长倍数不固定，地址也可能变化。",
        ),
        Frame(
            7,
            ["[1, 2]", "2", "> 2"],
            "pop 移除末尾的 3，保留已分配的空间。",
        ),
        Frame(
            8,
            ["[1, 2]", "2", "> 2"],
            "只打印有效元素。再追加一个元素可复用空位。",
        ),
    ],
    output: "[1, 2]",
};

pub(super) const MAP: Lesson = Lesson {
    title: "HashMap",
    course: (4, 8),
    question: "同一个键插入两次，条目会增加吗？",
    lines: &[
        "let mut m = std::collections::HashMap::new();",
        r#"m.insert("A", 1);"#,
        r#"m.insert("B", 2);"#,
        r#"let old = m.insert("A", 3);"#,
        r#"println!("{old:?}");"#,
        r#"println!("{:?}", m.get("A"));"#,
        r#"println!("{:?}", m.get("C"));"#,
    ],
    tracks: ["键 A", "键 B", "结果"],
    frames: &[
        Frame(
            1,
            ["—", "—", "空表"],
            "按键展示内容，行的先后不代表哈希表的遍历顺序。",
        ),
        Frame(2, ["1", "—", "None"], "首次插入 A，没有旧值。"),
        Frame(3, ["1", "2", "None"], "新增 B，现在有两个不同的键。"),
        Frame(
            4,
            ["3", "2", "Some(1)"],
            "A 的值从 1 更新为 3，insert 返回旧值，条目仍是两个。",
        ),
        Frame(
            6,
            ["3", "2", "Some(3)"],
            "get 找到 A，返回对当前值的共享引用。",
        ),
        Frame(
            7,
            ["3", "2", "None"],
            "没有 C。查询缺失的键不会插入新条目。",
        ),
    ],
    output: "Some(1) Some(3) None",
};

pub(super) const ITERATOR: Lesson = Lesson {
    title: "迭代器",
    course: (7, 3),
    question: "调用 map 时就会计算所有元素吗？",
    lines: &[
        "let src = [1, 2, 3, 4];",
        "let mut it = src.into_iter()",
        "    .filter(|x| x % 2 == 0)",
        "    .map(|x| x * 10);",
        "let first = it.next();",
        "let rest: Vec<_> = it.collect();",
        r#"println!("{first:?} {rest:?}");"#,
    ],
    tracks: ["取出", "filter", "map"],
    frames: &[
        Frame(1, ["—", "—", "—"], "源数组按 1 到 4 的顺序提供元素。"),
        Frame(
            4,
            ["—", "未执行", "未执行"],
            "filter 和 map 组装了惰性迭代器，尚未请求元素。",
        ),
        Frame(
            5,
            ["1", "跳过", "—"],
            "next 请求一个结果。1 是奇数，继续拉取。",
        ),
        Frame(
            5,
            ["2", "保留", "20"],
            "2 通过过滤，乘以 10。next 返回 Some(20)，暂停拉取。",
        ),
        Frame(6, ["3", "跳过", "—"], "collect 继续消费剩余元素，跳过 3。"),
        Frame(
            6,
            ["4", "保留", "40"],
            "4 转为 40。迭代器耗尽，收集结果只有 [40]。",
        ),
        Frame(
            7,
            ["结束", "保留 2 个", "20、40"],
            "首个结果已被 next 取走，collect 不会从头开始。",
        ),
    ],
    output: "Some(20) [40]",
};
