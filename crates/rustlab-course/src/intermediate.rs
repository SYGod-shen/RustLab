//! TaskFlow's persistence, abstraction and CLI exercises, stages 5–7.
use crate::Lesson;

const TEMP: &str = "tempfile = \"3\"\n";
const JSON: &str = "serde = { version = \"1\", features = [\"derive\"] }\nserde_json = \"1\"\n";

pub(crate) fn lessons() -> Vec<Lesson> {
    let mut out = Vec::with_capacity(30);
    persistence(&mut out);
    abstraction(&mut out);
    engineering(&mut out);
    out
}

fn indent(source: &str) -> String {
    source.lines().map(|line| format!("    {line}\n")).collect()
}

// Keep the demo and exercise as independent binary entry points. Only the
// target function body changes between the starter and reference solution.
#[allow(clippy::too_many_arguments)]
fn unit(
    stage: u8,
    number: u8,
    title: &str,
    goal: &str,
    explanation: &str,
    hint: &str,
    dependencies: &[&str],
    prelude: &str,
    demo: &str,
    signature: &str,
    body: &str,
    call: &str,
    tests: &str,
) -> Lesson {
    let main = |code: &str| format!("fn main() {{\n{}}}\n", indent(code));
    let project = |answer: &str| {
        format!(
            "{prelude}\n{signature} {{\n{}}}\n\n{}",
            indent(answer),
            main(call)
        )
    };
    let mut lesson = Lesson::new(
        stage,
        number,
        title,
        goal,
        explanation,
        &format!("{prelude}\n{}", main(demo)),
        &project("todo!()"),
        &project(body),
        &format!("#[test]\nfn verify() {{\n{}}}", indent(tests)),
        hint,
    );
    lesson.deps = dependencies.concat();
    lesson
}

fn persistence(out: &mut Vec<Lesson>) {
    out.push(unit(5,1, "越界、panic 与可恢复的失败",
        "任务列表从 1 开始编号。读取指定行，编号为 0 或越界时返回 None。",
        "把示例的 i 改成 10，观察直接索引怎样触发 panic。程序内部约束可以用 assert! 检查，用户输入却可能随时出错。先用 checked_sub 避免无符号整数下溢，再用 get 返回 Option。",
        "匹配 row.checked_sub(1)，有下标时返回 tasks.get(i)。", &[], "",
        r#"let titles = ["写代码", "验收"];
let i = 1;
println!("安全访问 {:?}", titles.get(i));
println!("直接索引 {}", titles[i]);"#,
        "fn task_at(tasks: &[String], row: usize) -> Option<&String>",
        "match row.checked_sub(1) {\n    Some(i) => tasks.get(i),\n    None => None,\n}",
        r#"let tasks = ["写周报".to_string()];
println!("{:?} / {:?}", task_at(&tasks, 1), task_at(&tasks, 2));"#,
        r#"let tasks = ["A".to_string(), "B".to_string()];
assert_eq!(task_at(&tasks, 2), Some(&tasks[1]));
assert_eq!(task_at(&tasks, 0), None);
assert_eq!(task_at(&tasks, usize::MAX), None);
assert_eq!(task_at(&[], 1), None);"#));

    out.push(unit(5,2, "用 Result 解释输入错误",
        "解析两侧允许空格的任务编号。只有正整数有效，0 返回“编号从 1 开始”，格式错误返回“编号格式错误”。",
        "Option 只有缺失这一种失败形式。Result<T, E> 让调用者按错误类型决定提示内容。parse::<u32>() 同时检查数字格式和范围，负数和溢出都进入 Err。",
        "先 trim，再匹配 Ok(0)、Ok(id) 和 Err(_) 三个分支。", &[], "",
        r#"for text in ["19", "0", "-2", "明天"] {
    println!("{text} → {:?}", text.parse::<u32>());
}"#,
        "fn parse_id(raw: &str) -> Result<u32, &'static str>",
        r#"match raw.trim().parse::<u32>() {
    Ok(0) => Err("编号从 1 开始"),
    Ok(id) => Ok(id),
    Err(_) => Err("编号格式错误"),
}"#,
        r#"println!("{:?}", parse_id(" 42 "));"#,
        r#"assert_eq!(parse_id(" 9 "), Ok(9));
assert_eq!(parse_id("0"), Err("编号从 1 开始"));
for raw in ["-1", "", "4294967296"] {
    assert_eq!(parse_id(raw), Err("编号格式错误"));
}"#));

    out.push(unit(5,3, "让问号运算符传播错误",
        "批量导入时，将两段文本解析为 (项目号, 任务号)。保留最先遇到的 ParseIntError。",
        "在返回 Result 的函数中，表达式后的 ? 提取 Ok 内部值，遇到 Err 就提前返回。示例对比手动 match 与简写形式。错误会传到实际需要展示提示的调用者。",
        "对两次 trim().parse::<u32>() 分别使用 ?，最后将元组放入 Ok。", &[],
        "use std::num::ParseIntError;\n",
        r#"fn read(text: &str) -> Result<u32, ParseIntError> {
    let id = match text.parse::<u32>() {
        Ok(n) => n,
        Err(e) => return Err(e),
    };
    Ok(id)
}
println!("{:?}", read("ID-7"));"#,
        "fn parse_pair(project: &str, task: &str) -> Result<(u32, u32), ParseIntError>",
        "let project = project.trim().parse()?;\nlet task = task.trim().parse()?;\nOk((project, task))",
        r#"println!("{:?}", parse_pair("1", " 27 "));"#,
        r#"assert_eq!(parse_pair(" 2", "3 "), Ok((2, 3)));
assert_eq!(parse_pair("", "oops").unwrap_err(), "".parse::<u32>().unwrap_err());
assert!(parse_pair("8", "-1").is_err());"#));

    out.push(unit(5,4, "给标题校验定义错误类型",
        "校验去掉首尾空白的标题，接受 1 到 8 个 Unicode 标量值。为空或超长时返回对应的 TitleError，超长错误携带实际长度。",
        "枚举使错误分支可以被穷尽匹配。Display 负责给用户阅读的文本，Error 使这个类型可以接入通用错误接口。len 统计字节，chars().count() 统计 Unicode 标量值，组合字符可能占多个标量值。",
        "先 trim 再计数。长度为 0 用 Empty，大于 8 用 TooLong(n)。", &[],
        r#"#[derive(Debug, PartialEq)]
enum TitleError { Empty, TooLong(usize) }
impl std::fmt::Display for TitleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => write!(f, "标题为空"),
            Self::TooLong(n) => write!(f, "长度为 {n}，上限为 8"),
        }
    }
}
impl std::error::Error for TitleError {}
"#,
        r#"println!("{}", TitleError::Empty);
println!("{}", TitleError::TooLong(11));"#,
        "fn validate(s: &str) -> Result<&str, TitleError>",
        "let s = s.trim();\nmatch s.chars().count() {\n    0 => Err(TitleError::Empty),\n    1..=8 => Ok(s),\n    n => Err(TitleError::TooLong(n)),\n}",
        r#"if let Err(e) = validate(" ") { println!("创建失败：{e}"); }"#,
        r#"assert_eq!(validate("   "), Err(TitleError::Empty));
assert_eq!(validate("  待验收  "), Ok("待验收"));
assert_eq!(validate("12345678"), Ok("12345678"));
assert_eq!(validate("123456789"), Err(TitleError::TooLong(9)));"#));

    out.push(unit(5,5, "用 From 合并不同来源的错误",
        "导入格式为 编号|标题 的任务。缺少分隔符返回 MissingField，编号解析失败保留标准库的原始错误。",
        "同一条记录可能在多个环节失败。先用 ok_or 把缺失值变为业务错误，再用 ? 传播解析错误。返回类型不同的时候，From 实现负责转换，外层仍能读取底层错误。",
        "先 split_once('|')，再对编号调用 parse::<u32>()?，保留标题后续的竖线。", &[],
        r#"#[derive(Debug)]
enum ImportError { MissingField, Number(std::num::ParseIntError) }
impl From<std::num::ParseIntError> for ImportError {
    fn from(error: std::num::ParseIntError) -> Self { Self::Number(error) }
}
"#,
        r#"let n: Result<u32, ImportError> = "A".parse::<u32>().map_err(ImportError::from);
if let Err(ImportError::Number(e)) = n { println!("无效编号：{e}"); }"#,
        "fn parse_line(s: &str) -> Result<(u32, &str), ImportError>",
        "let (id, title) = s.split_once('|').ok_or(ImportError::MissingField)?;\nOk((id.trim().parse()?, title.trim()))",
        r#"println!("{:?}", parse_line("12 | 更新文档"));"#,
        r#"assert_eq!(parse_line(" 5 | 修复|验收 ").unwrap(), (5, "修复|验收"));
assert!(matches!(parse_line("42"), Err(ImportError::MissingField)));
assert!(matches!(parse_line("abc|标题"), Err(ImportError::Number(_))));"#));

    out.push(unit(5,6, "路径、目录和 UTF-8 文件",
        "在指定目录下创建 data 子目录，把标题原样保存到 data/title.txt 并返回文件路径。允许覆盖同名练习文件。",
        "Path 表示借用的路径，PathBuf 拥有路径。join 自动使用当前平台的路径规则。create_dir_all 可以重复执行，fs::write 会替换目标文件。示例使用临时目录，离开作用域后自动清理。",
        "先创建 root.join(\"data\")，用 ? 传播目录和写入错误。", &[TEMP],
        "use std::{fs, io, path::{Path, PathBuf}};\n",
        r#"let dir = tempfile::tempdir().unwrap();
let path = dir.path().join("任务.txt");
fs::write(&path, "读文档").unwrap();
println!("{} → {}", path.display(), fs::read_to_string(&path).unwrap());"#,
        "fn save_title(root: &Path, title: &str) -> io::Result<PathBuf>",
        "let dir = root.join(\"data\");\nfs::create_dir_all(&dir)?;\nlet file = dir.join(\"title.txt\");\nfs::write(&file, title)?;\nOk(file)",
        r#"let dir = tempfile::tempdir().unwrap();
println!("{:?}", save_title(dir.path(), "整理笔记"));"#,
        r#"let dir = tempfile::tempdir().unwrap();
let path = save_title(dir.path(), "进度 50%").unwrap();
assert_eq!(path, dir.path().join("data/title.txt"));
assert_eq!(fs::read_to_string(&path).unwrap(), "进度 50%");
save_title(dir.path(), "完成").unwrap();
assert_eq!(fs::read_to_string(&path).unwrap(), "完成");
assert!(save_title(&path, "冲突").is_err());"#));

    out.push(unit(5,7, "缓冲读写与逐行导入",
        "读取一行一个标题的清单，去除首尾空白，跳过空行。每个有效标题写一行，返回已写入的任务数。",
        "BufRead::lines 产生一连串 io::Result，非法 UTF-8 等错误可能在读取中途才出现。BufWriter 可以合并小块写入，显式 flush 让最后一次写入的异常也能被调用者看到。",
        "对每一行先用 ? 取值，trim 后用 writeln! 写入，最后调用 flush。", &[],
        "use std::io::{self, BufRead, BufWriter, Write};\n",
        r#"let data = "读取\r\n  \n验证\n".as_bytes();
for line in data.lines() { println!("{:?}", line.unwrap()); }"#,
        "fn import(reader: impl BufRead, out: impl Write) -> io::Result<usize>",
        r#"let mut writer = BufWriter::new(out);
let mut count = 0;
for line in reader.lines() {
    let line = line?;
    let title = line.trim();
    if !title.is_empty() {
        writeln!(writer, "{title}")?;
        count += 1;
    }
}
writer.flush()?;
Ok(count)"#,
        r#"let mut data = Vec::new();
let count = import(" 写代码 \n\n测试".as_bytes(), &mut data).unwrap();
println!("共 {count} 项：\n{}", String::from_utf8(data).unwrap());"#,
        r#"let mut out = Vec::new();
assert_eq!(import(" A\r\n\n   B  ".as_bytes(), &mut out).unwrap(), 2);
assert_eq!(out, b"A\nB\n");
assert!(import(&[0xff][..], io::sink()).is_err());"#));

    let model = r#"use serde::{Deserialize, Serialize};
#[derive(Debug, Serialize, Deserialize, PartialEq)]
struct Task {
    title: String,
    #[serde(default)]
    done: bool,
}
"#;
    out.push(unit(5,8, "Serde 序列化任务清单",
        "把任务切片编码成紧凑 JSON 数组。保留中文、双引号、换行和完成标记。",
        "derive(Serialize) 让 Serde 按字段写出对象。让 serde_json 处理字符串转义，手动拼接 JSON 容易把标题中的引号误当作结构。比较普通输出和 pretty 输出的区别。",
        "直接返回 serde_json::to_string(tasks) 产生的 Result。", &[JSON], model,
        r#"let task = Task { title: "读 \"Rust\"".into(), done: true };
println!("{}", serde_json::to_string_pretty(&task).unwrap());"#,
        "fn encode(tasks: &[Task]) -> serde_json::Result<String>",
        "serde_json::to_string(tasks)",
        r#"let task = Task { title: "复习借用".into(), done: false };
println!("{}", encode(&[task]).unwrap());"#,
        r#"assert_eq!(encode(&[]).unwrap(), "[]");
let tasks = [Task { title: "读\n\"书\"".into(), done: true }];
let json = encode(&tasks).unwrap();
assert_eq!(serde_json::from_str::<Vec<Task>>(&json).unwrap(), tasks);
assert!(!json.contains('\n'));"#));

    out.push(unit(5,9, "反序列化与旧数据兼容",
        "读取一个 JSON 任务数组。旧记录缺少 done 时默认为 false，格式不符或缺少 title 的记录必须产生错误。",
        "Deserialize 从文本构造 Rust 值。字段上的 serde(default) 只在字段缺失时调用默认值，错误类型仍会被拒绝。把无效文件当空列表可能导致下一次保存覆盖原始数据。",
        "由返回类型推断 Vec<Task>，直接调用 serde_json::from_str。", &[JSON], model,
        r#"for raw in ["{\"title\":\"旧任务\"}", "{\"done\":false}"] {
    println!("{:?}", serde_json::from_str::<Task>(raw));
}"#,
        "fn decode(raw: &str) -> serde_json::Result<Vec<Task>>",
        "serde_json::from_str(raw)",
        r#"println!("{:?}", decode("[{\"title\":\"导入\"}]"));"#,
        r#"assert_eq!(decode("[{\"title\":\"A\"}]").unwrap(), vec![Task { title: "A".into(), done: false }]);
assert!(decode("[{\"done\":true}]").is_err());
assert!(decode("[{\"title\":\"A\",\"done\":1}]").is_err());
assert!(decode("{").is_err());"#));

    out.push(unit(5,10, "阶段考核 · 重启后找回任务",
        "实现 sync。读取 JSON 清单，文件不存在时从空列表开始。传入 Some(task) 就追加并保存，传入 None 只读。损坏的数据必须保留并返回 InvalidData。",
        "这次把文件系统、反序列化和错误传播放到同一条路径上。只把 NotFound 解释为首次运行，其他 I/O 错误继续上报。只读时不要创建或改写文件。\n\n运行练习会在当前项目中使用 taskflow.json。「连续自测」另用临时文件，逐步对照返回的清单与文件内容。尝试追加到损坏的 JSON 时，除了检查错误类型，还要核对原文件的每个字节。自测不计分。",
        "先匹配 read_to_string 的错误种类。用 io::Error::new 包装解析错误，确认读取成功后再写入。", &[JSON, TEMP],
        &format!("{model}use std::{{fs, io, path::Path}};\n"),
        r#"let example = Task { title: "写周报".into(), done: false };
let raw = serde_json::to_string(&[example]).unwrap();
println!("存储格式：{raw}");
println!("恢复后：{:?}", serde_json::from_str::<Vec<Task>>(&raw).unwrap());"#,
        "fn sync(path: &Path, new_task: Option<Task>) -> io::Result<Vec<Task>>",
        r#"let mut tasks: Vec<Task> = match fs::read_to_string(path) {
    Ok(raw) => serde_json::from_str(&raw)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?,
    Err(e) if e.kind() == io::ErrorKind::NotFound => Vec::new(),
    Err(e) => return Err(e),
};
if let Some(task) = new_task {
    tasks.push(task);
    let json = serde_json::to_vec_pretty(&tasks).map_err(io::Error::other)?;
    fs::write(path, json)?;
}
Ok(tasks)"#,
        r#"let task = Task { title: "练习持久化".into(), done: false };
println!("{:?}", sync(Path::new("taskflow.json"), Some(task)));"#,
        r#"let tmp = tempfile::tempdir().unwrap();
let file = tmp.path().join("tasks.json");
assert!(sync(&file, None).unwrap().is_empty());
assert!(!file.exists());
for title in ["甲", "乙"] {
    sync(&file, Some(Task { title: title.into(), done: true })).unwrap();
}
let tasks = sync(&file, None).unwrap();
assert_eq!(tasks.len(), 2);
assert_eq!(tasks[1].title, "乙");
assert!(tasks[0].done);
fs::write(&file, "{坏文件").unwrap();
let extra = Task { title: "丙".into(), done: false };
assert_eq!(sync(&file, Some(extra)).unwrap_err().kind(), io::ErrorKind::InvalidData);
assert_eq!(fs::read_to_string(&file).unwrap(), "{坏文件");"#));
}

fn abstraction(out: &mut Vec<Lesson>) {
    out.push(unit(6,1, "泛型函数 · 查找末项",
        "从任意类型的任务切片中借用最后一项，空切片返回 None。无需复制元素。",
        "T 是调用时确定的具体类型。返回 &T 保留所有权，即使 T 没有实现 Copy 或 Clone 也能使用。试着把示例的数字换成 String。",
        "切片提供 last()，其返回值正好是 Option<&T>。", &[], "",
        r#"fn first<T>(list: &[T]) -> Option<&T> { list.first() }
println!("{:?} {:?}", first(&[10, 20]), first(&["甲", "乙"]));"#,
        "fn latest<T>(tasks: &[T]) -> Option<&T>", "tasks.last()",
        r#"let tasks = [String::from("草稿"), String::from("定稿")];
println!("{:?}", latest(&tasks));"#,
        r#"struct Record;
let rows = [Record, Record];
assert!(std::ptr::eq(latest(&rows).unwrap(), &rows[1]));
assert_eq!(latest(&[2, 4]), Some(&4));
assert_eq!(latest::<u8>(&[]), None);"#));

    out.push(unit(6,2, "泛型结构体与方法",
        "给 Page<T> 编写加载函数。分页偏移量从 0 开始，返回本页第一条记录的绝对位置和借用，空页返回 None。",
        "结构体上的 T 需要在 impl 块上再次声明。页码和条目类型彼此独立，Page<String> 与 Page<u64> 可以共用同一段逻辑。",
        "先对 page.items.first() 使用 ?，再构造包含 page.offset 的元组。", &[],
        "struct Page<T> { offset: usize, items: Vec<T> }\nimpl<T> Page<T> {\n    fn len(&self) -> usize { self.items.len() }\n}\n",
        r#"let page = Page { offset: 10, items: vec!["待办", "完成"] };
println!("从 {} 起，共 {} 项", page.offset, page.len());"#,
        "fn first_row<T>(page: &Page<T>) -> Option<(usize, &T)>",
        "Some((page.offset, page.items.first()?))",
        r#"let page = Page { offset: 5, items: vec![42] };
println!("{:?}", first_row(&page));"#,
        r#"let page = Page { offset: 28, items: vec![String::from("新任务")] };
assert_eq!(first_row(&page), Some((28, &page.items[0])));
assert_eq!(first_row(&Page::<u64> { offset: 8, items: vec![] }), None);"#));

    let display = r#"trait Caption {
    fn title(&self) -> &str;
    fn label(&self) -> String { format!("[任务] {}", self.title()) }
}
struct Task(String);
impl Caption for Task { fn title(&self) -> &str { &self.0 } }
struct Note;
impl Caption for Note {
    fn title(&self) -> &str { "复习" }
    fn label(&self) -> String { format!("[笔记] {}", self.title()) }
}
"#;
    out.push(unit(6,3, "Trait 与默认方法",
        "编写通用列表渲染函数，调用 Caption 的 label 方法并在前面添加编号和一个空格。",
        "trait 约定一组可调用的行为。Task 使用默认 label，Note 重写了它。使用者依赖这份契约，后续新增类型也可以沿用同一渲染函数。",
        "参数 item 实现了 Caption，调用 item.label() 可以保留各类型自己的格式。", &[], display,
        r#"println!("{}", Task("验收".into()).label());
println!("{}", Note.label());"#,
        "fn render(index: u32, item: &impl Caption) -> String",
        r#"format!("{index} {}", item.label())"#,
        r#"println!("{}", render(3, &Note));"#,
        r#"assert_eq!(render(7, &Task("测试".into())), "7 [任务] 测试");
assert_eq!(render(2, &Note), "2 [笔记] 复习");"#));

    out.push(unit(6,4, "多个 Trait 约束与 where",
        "比较两个任务的优先级，返回较大值的显示文本。值相等时保留左边。",
        "Ord 提供全序比较，Display 提供面向用户的显示。泛型函数只有声明所需约束后才能使用这些行为。where 子句可以把较长的约束移到参数列表之后。",
        "使用 if left >= right 选出引用，再调用 to_string。", &[],
        "use std::fmt::Display;\n",
        r#"fn log<T: Display>(priority: T) { println!("优先级 {priority}"); }
log(2);
log("紧急");"#,
        "fn higher<T>(left: &T, right: &T) -> String\nwhere T: Ord + Display,",
        "let value = if left >= right { left } else { right };\nvalue.to_string()",
        r#"println!("{}", higher(&2, &10));"#,
        r#"assert_eq!(higher(&3, &12), "12");
assert_eq!(higher(&String::from("B"), &String::from("A")), "B");
assert_eq!(higher(&-1, &-1), "-1");"#));

    out.push(unit(6,5, "impl Trait 与 dyn Trait",
        "把不同类型的任务、笔记组合成一个摘要。按传入顺序逐项调用 label，使用换行连接，不添加末尾换行。",
        "返回 impl Caption 隐藏一种确定的具体类型。&dyn Caption 在运行时通过虚表选择实现，所以同一个切片可装入不同类型的引用。这里用借用避免为每条数据单独分配内存。",
        "循环收集 item.label() 返回的 String，最后调用 join(\"\\n\")。", &[], display,
        r#"fn default_item() -> impl Caption { Task("开始".into()) }
let task = default_item();
let items: [&dyn Caption; 2] = [&task, &Note];
for item in items { println!("{}", item.label()); }"#,
        "fn summary(items: &[&dyn Caption]) -> String",
        "let mut labels = Vec::new();\nfor item in items { labels.push(item.label()); }\nlabels.join(\"\\n\")",
        r#"println!("{}", summary(&[&Task("评审".into()), &Note]));"#,
        r#"assert_eq!(summary(&[]), "");
assert_eq!(summary(&[&Note, &Task("发布".into())]), "[笔记] 复习\n[任务] 发布");"#));

    out.push(unit(6,6, "为仓库定义关联类型",
        "从任意 Repository 中按索引查找任务，返回对该仓库 Item 的借用。索引从 0 开始。",
        "关联类型把输出与某个实现绑定。对一个给定仓库 R，R::Item 表示它负责存储的元素类型。修改示例中的 Vec 元素类型，观察返回值类型如何一起变化。",
        "使用仓库的 fetch 方法，返回类型已由 R::Item 指定。", &[],
        r#"trait Repository {
    type Item;
    fn fetch(&self, i: usize) -> Option<&Self::Item>;
}
impl<T> Repository for Vec<T> {
    type Item = T;
    fn fetch(&self, i: usize) -> Option<&T> { self.get(i) }
}
"#,
        r#"let tasks = vec!["写接口", "测接口"];
println!("{:?}", tasks.fetch(1));"#,
        "fn lookup<R: Repository>(repo: &R, index: usize) -> Option<&R::Item>",
        "repo.fetch(index)",
        r#"println!("{:?}", lookup(&vec![9, 17], 0));"#,
        r#"let tasks = vec!["起草".to_owned(), "验收".to_owned()];
assert_eq!(lookup(&tasks, 1), Some(&tasks[1]));
assert_eq!(lookup(&vec![4_u16], 8), None);"#));

    out.push(unit(6,7, "生命周期省略与显式标注",
        "从主标题和备用标题中选择展示文本。先去除首尾空白，主标题为空时才使用备用标题，直接返回原字符串的切片。",
        "只有一个输入引用时，编译器通常能把输出生命周期关联到它。这里结果可能来自两个输入，统一标注 'a 表示结果只在两者都有效的范围内使用。标注不会延长任何字符串的存活时间。",
        "判断 title.trim().is_empty()，两个分支都返回 &str。", &[], "",
        r#"fn preview(text: &str) -> &str { text.trim() }
let title = String::from("  文档  ");
println!("{}", preview(&title));"#,
        "fn choose<'a>(title: &'a str, fallback: &'a str) -> &'a str",
        "let title = title.trim();\nif title.is_empty() { fallback.trim() } else { title }",
        r#"println!("{}", choose("  ", "未命名"));"#,
        r#"let title = String::from("  正文 ");
let alt = String::from(" 备选 ");
assert!(std::ptr::eq(choose(&title, &alt), title.trim()));
assert!(std::ptr::eq(choose(" ", &alt), alt.trim()));"#));

    out.push(unit(6,8, "借用数据的结构体",
        "将一行 编号:标题 拆成 TaskView，编号为 u32，标题借用原文本。忽略两端空白，缺少冒号、编号无效或标题为空时返回 None。",
        "TaskView<'a> 携带借来的标题，所以原始输入必须活得足够久。返回类型中的 '_ 让编译器根据唯一的输入引用推断生命周期。只拆分第一个冒号即可保留标题内部的标点。",
        "用 split_once(':')? 分开两部分，再用 parse().ok()? 将解析错误转成 None。", &[],
        "#[derive(Debug)]\nstruct TaskView<'a> { id: u32, title: &'a str }\n",
        r#"let line = String::from("7:部署");
let task = TaskView { id: 7, title: &line[2..] };
println!("{} {}", task.id, task.title);"#,
        "fn view(line: &str) -> Option<TaskView<'_>>",
        r#"let (id, title) = line.split_once(':')?;
let title = title.trim();
if title.is_empty() { return None; }
Some(TaskView { id: id.trim().parse().ok()?, title })"#,
        r#"println!("{:?}", view("12: 撰写周报"));"#,
        r#"let line = String::from(" 8 : 测试:验收 ");
let item = view(&line).unwrap();
assert_eq!((item.id, item.title), (8, "测试:验收"));
for invalid in ["", "x:任务", "2: ", "1"] { assert!(view(invalid).is_none()); }"#));

    out.push(unit(6,9, "状态模式 · 约束任务流转",
        "把 Pending 转为 Done。拒绝空白标题，成功时转移原有标题的所有权并保留文字。调用者只能归档已完成任务。",
        "将状态编码在类型中，函数签名就是允许的转换。Pending 和 Done 分别拥有 String，完成时消耗 Pending，所以同一份待办不能被重复提交。把示例中的 Done 换成 Pending 看编译器怎样阻止错误流转。",
        "先借用 task.0 校验，再把 String 移入 Done，无需 clone。", &[],
        r#"struct Pending(String);
#[derive(Debug)]
struct Done(String);
fn archive(task: Done) -> String { format!("已归档：{}", task.0) }
"#,
        r#"let task = Done("写测试".into());
println!("{}", archive(task));"#,
        "fn finish(task: Pending) -> Result<Done, &'static str>",
        r#"if task.0.trim().is_empty() { return Err("空标题"); }
Ok(Done(task.0))"#,
        r#"let done = finish(Pending("发布".into())).unwrap();
println!("{}", archive(done));"#,
        r#"assert_eq!(finish(Pending("  ".into())).unwrap_err(), "空标题");
assert_eq!(archive(finish(Pending("修复".into())).unwrap()), "已归档：修复");"#));

    out.push(unit(6,10, "阶段考核 · 在内存和文件之间切换",
        "实现统一的新增任务逻辑。拒绝空白、多行标题并返回 InvalidInput；合法标题去掉首尾空白后保存，返回存储中的全部标题。",
        "内存仓库适合测试，文件仓库用于跨次运行保存。新增逻辑只依赖 Store，读取和写入错误都需要传播。文件格式约定每行一个标题，所以嵌入回车或换行的内容必须拒绝。",
        "使用 &mut dyn Store 的 load 和 save 方法，修改读取出的列表，保存成功后再返回。", &[TEMP],
        r#"use std::{fs, io, path::PathBuf};
trait Store {
    fn load(&self) -> io::Result<Vec<String>>;
    fn save(&mut self, rows: &[String]) -> io::Result<()>;
}
#[derive(Default)]
struct Memory(Vec<String>);
impl Store for Memory {
    fn load(&self) -> io::Result<Vec<String>> { Ok(self.0.clone()) }
    fn save(&mut self, rows: &[String]) -> io::Result<()> {
        self.0 = rows.to_vec();
        Ok(())
    }
}
struct FileStore(PathBuf);
impl Store for FileStore {
    fn load(&self) -> io::Result<Vec<String>> {
        match fs::read_to_string(&self.0) {
            Ok(raw) => Ok(raw.lines().map(String::from).collect()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(e),
        }
    }
    fn save(&mut self, rows: &[String]) -> io::Result<()> {
        fs::write(&self.0, rows.join("\n"))
    }
}
"#,
        r#"let mut memory = Memory::default();
let tmp = tempfile::tempdir().unwrap();
let mut file = FileStore(tmp.path().join("tasks.txt"));
let stores: [&mut dyn Store; 2] = [&mut memory, &mut file];
for s in stores {
    s.save(&["发布".into()]).unwrap();
    println!("{:?}", s.load());
}"#,
        "fn add(store: &mut dyn Store, title: &str) -> io::Result<Vec<String>>",
        r#"if title.trim().is_empty() || title.contains(['\r', '\n']) {
    return Err(io::ErrorKind::InvalidInput.into());
}
let mut rows = store.load()?;
rows.push(title.trim().to_owned());
store.save(&rows)?;
Ok(rows)"#,
        r#"let mut memory = Memory::default();
println!("{:?}", add(&mut memory, "归档任务"));"#,
        r#"let mut memory = Memory::default();
let tmp = tempfile::tempdir().unwrap();
let path = tmp.path().join("tasks.txt");
let mut file = FileStore(path.clone());
let stores: [&mut dyn Store; 2] = [&mut memory, &mut file];
for s in stores {
    assert_eq!(add(s, " A ").unwrap(), ["A"]);
    assert_eq!(add(s, "乙").unwrap(), ["A", "乙"]);
    for bad in [" ", "A\nB", "x\r"] {
        assert_eq!(add(s, bad).unwrap_err().kind(), io::ErrorKind::InvalidInput);
    }
    assert_eq!(s.load().unwrap(), ["A", "乙"]);
}
assert_eq!(FileStore(path).load().unwrap(), ["A", "乙"]);
assert!(add(&mut FileStore(tmp.path().into()), "失败").is_err());"#));
}

fn engineering(out: &mut Vec<Lesson>) {
    out.push(unit(7,1, "闭包与只读捕获",
        "实现 any_match。给定一组标题和一个可重复调用的 Fn 谓词，找到第一项匹配就返回 true，空列表返回 false。",
        "闭包可以借用外层的关键词。Fn 表示调用时只需共享访问闭包，适合反复使用同一个筛选条件。比较示例中的闭包与普通函数，它们都能作为这里的参数。",
        "循环借用每个标题，调用 predicate(title)，一旦命中立即返回。", &[], "",
        r#"let keyword = String::from("测试");
let matches = |title: &str| title.contains(&keyword);
println!("{} / {}", matches("集成测试"), matches("写文档"));
println!("关键词仍可用：{keyword}");"#,
        "fn any_match(tasks: &[&str], predicate: impl Fn(&str) -> bool) -> bool",
        "for title in tasks {\n    if predicate(title) { return true; }\n}\nfalse",
        r#"let suffix = "测试";
println!("{}", any_match(&["写代码", "写测试"], |s| s.ends_with(suffix)));"#,
        r#"assert!(!any_match(&[], |_| true));
assert!(!any_match(&["记录"], str::is_empty));
assert!(any_match(&["验收", "禁止访问"], |s| {
    assert_ne!(s, "禁止访问");
    s == "验收"
}));"#));

    out.push(unit(7,2, "FnMut 与 FnOnce 回调",
        "按顺序通知每个任务的进度，每个标题调用一次 visit。全部完成后调用一次 finish 并返回它产生的汇总，即使列表为空也要收尾。",
        "修改捕获变量的闭包通常需要 FnMut。把捕获的非 Copy 值移出闭包体时，闭包只能消费一次，使用 FnOnce。move 指定捕获方式，能否重复调用还取决于闭包体怎么用这些值。",
        "visit 参数需要 mut。循环结束后以 finish() 作为尾表达式。", &[], "",
        r#"let mut count = 0;
let mut tick = || { count += 1; count };
println!("第 {} 步", tick());
let report = String::from("已完成");
let take = move || report;
println!("{}", take());"#,
        "fn process(tasks: &[&str], mut visit: impl FnMut(&str), finish: impl FnOnce() -> String) -> String",
        "for task in tasks { visit(task); }\nfinish()",
        r#"let mut log = Vec::new();
let done = String::from("完成");
let result = process(&["录入", "保存"], |s| log.push(s.to_owned()), move || done);
println!("{log:?} {result}");"#,
        r#"let mut trace = String::new();
let note = String::from("收尾");
assert_eq!(process(&["A","B"], |t| trace.push_str(t), move || note), "收尾");
assert_eq!(trace, "AB");
assert_eq!(process(&[], |_| panic!(), || "空".into()), "空");"#));

    out.push(unit(7,3, "迭代器、过滤与收集",
        "只保留包含关键词的标题。去除两侧空白、排除空标题，按原顺序返回借用切片，保留重复项。",
        "iter 借用元素，iter_mut 借用可修改的元素，into_iter 可以取得容器中元素的所有权。map 和 filter 只描述处理步骤，使用 collect 消费迭代器时才会实际执行。",
        "先 iter().map(|s| s.trim())，再 filter，最后 collect。输出生命周期来自 tasks。", &[], "",
        r#"let mut titles = vec![String::from("草稿"), String::from("任务")];
for title in titles.iter_mut() { title.push('!'); }
let lengths: Vec<_> = titles.iter().map(|s| s.chars().count()).collect();
println!("{lengths:?}");
for title in titles { println!("{title}"); }"#,
        "fn filter_titles<'a>(tasks: &'a [String], keyword: &str) -> Vec<&'a str>",
        "tasks.iter()\n    .map(|s| s.trim())\n    .filter(|s| !s.is_empty() && s.contains(keyword))\n    .collect()",
        r#"let tasks = [" 写文档 ".to_owned(), "验收".to_owned()];
println!("{:?}", filter_titles(&tasks, "文档"));"#,
        r#"let tasks = [" A ", " ", "乙", "A"].map(String::from);
assert_eq!(filter_titles(&tasks, "A"), ["A", "A"]);
assert_eq!(filter_titles(&tasks, ""), ["A", "乙", "A"]);
assert!(filter_titles(&tasks, "X").is_empty());"#));

    out.push(unit(7,4, "IntoIterator 与 fold 统计",
        "任务状态 true 为已完成，false 为待办。接受任意产生 bool 的可迭代值，单次遍历返回 (待办数, 已完成数)。",
        "IntoIterator 允许数组、向量和已有迭代器调用同一个函数。fold 从初始状态开始，每消费一个元素就产生新的累积值。初始元组也决定空输入的结果。",
        "从 (0, 0) 开始，闭包参数解构为 (open, done) 和 flag，每次只增加其中一个计数。", &[], "",
        r#"let times = [5, 15, 8];
let minutes = times.into_iter().fold(0, |sum, n| sum + n);
println!("总耗时 {minutes} 分钟");"#,
        "fn count(status: impl IntoIterator<Item = bool>) -> (usize, usize)",
        "status.into_iter().fold((0, 0), |(open, done), flag| {\n    if flag { (open, done + 1) } else { (open + 1, done) }\n})",
        r#"println!("{:?}", count(vec![false, true, true]));"#,
        r#"assert_eq!(count([]), (0, 0));
assert_eq!(count([true, false, false]), (2, 1));
assert_eq!(count((0..6).map(|n| n < 4)), (2, 4));"#));

    let mut modules = unit(
        7,
        5,
        "拆分文件与控制可见性",
        "打开 src/domain.rs，使用公开的 Task::new 构造任务并通过 title 读取标题。合法任务返回带有序号的文本，空标题返回 None。",
        "mod domain 把同目录下的 domain.rs 纳入当前 crate。use 缩短调用路径。公开结构体的字段默认仍是私有的，构造函数统一维护去空白与非空约束。",
        "使用 Task::new(title)?，再通过公开方法读取标题，避免直接访问私有字段。",
        &[],
        "mod domain;\nuse domain::Task;\n",
        r#"let task = Task::new("   整理代码   ").unwrap();
println!("标题：{}", task.title());"#,
        "fn row(index: usize, title: &str) -> Option<String>",
        "let task = Task::new(title)?;\nSome(format!(\"{index}. {}\", task.title()))",
        r#"println!("{:?}", row(2, "  部署  "));"#,
        r#"assert_eq!(row(1, "  录入 ").as_deref(), Some("1. 录入"));
assert_eq!(row(2, "   "), None);"#,
    );
    modules.files.insert(
        "src/domain.rs".into(),
        r#"pub struct Task { title: String }
impl Task {
    pub fn new(title: &str) -> Option<Self> {
        let title = title.trim();
        if title.is_empty() { return None; }
        Some(Self { title: title.to_owned() })
    }
    pub fn title(&self) -> &str { &self.title }
}
"#
        .into(),
    );
    out.push(modules);

    let mut workspace = unit(
        7,
        6,
        "Package、Crate 与 Workspace",
        "调用同一工作空间内的 taskflow_support 库，输出“[状态] 标题”。查看两个 Cargo.toml 和库入口，理解包之间的边界。",
        "一个 Cargo 包可以有多个 crate。二进制入口在 src/main.rs，库入口在 src/lib.rs。当前包用 path 引用 support 子包，工作空间共享锁文件和构建目录。可在项目目录执行 mise exec -- cargo test --workspace 验证所有成员。",
        "使用 taskflow_support::status(done) 获取状态标签。",
        &["taskflow_support = { path = \"support\" }\n"],
        "",
        r#"for done in [true, false] { println!("{}", taskflow_support::status(done)); }"#,
        "fn describe(title: &str, done: bool) -> String",
        r#"format!("[{}] {title}", taskflow_support::status(done))"#,
        r#"println!("{}", describe("拆分模块", true));"#,
        r#"assert_eq!(describe("发布", true), "[完成] 发布");
assert_eq!(describe("修复", false), "[待办] 修复");"#,
    );
    workspace.files.insert(
        "support/Cargo.toml".into(),
        "[package]\nname = \"taskflow_support\"\nversion = \"0.1.0\"\nedition = \"2024\"\n".into(),
    );
    workspace.files.insert("support/src/lib.rs".into(), "pub fn status(done: bool) -> &'static str {\n    if done { \"完成\" } else { \"待办\" }\n}\n".into());
    out.push(workspace);

    out.push(unit(7,7, "Feature、条件编译与构建配置",
        "编写任务列表的显示逻辑。默认只输出标题，启用 verbose 功能时输出“编号 | 标题”。",
        "Cargo.toml 的 features 表声明可选功能。#[cfg] 可以移除未启用的代码，cfg! 返回编译期布尔值。默认 dev 配置便于调试，release 配置优先优化。分别试运行 mise exec -- cargo run 和 mise exec -- cargo run --release --features verbose。",
        "可以使用 if cfg!(feature = \"verbose\")，再观察编译期条件如何控制输出。", &["\n[features]\nverbose = []\n"],
        r#"#[cfg(feature = "verbose")]
const MODE: &str = "详细";
#[cfg(not(feature = "verbose"))]
const MODE: &str = "精简";
"#,
        r#"println!("模式：{MODE}，调试断言：{}", cfg!(debug_assertions));"#,
        "fn display(id: u32, title: &str) -> String",
        r#"if cfg!(feature = "verbose") {
    format!("{id} | {title}")
} else {
    title.to_owned()
}"#,
        r#"println!("{}", display(12, "文档自查"));"#,
        r#"if cfg!(feature = "verbose") {
    assert_eq!(display(3, "写作"), "3 | 写作");
} else {
    assert_eq!(display(3, "写作"), "写作");
    assert_eq!(display(5, ""), "");
}"#));

    out.push(unit(7,8, "测试驱动的任务搜索",
        "先读文件顶部的单元测试。实现 matches，让搜索忽略 ASCII 大小写以及关键词首尾空白，空关键词匹配全部标题。再补充一个中文用例。",
        "先运行测试，阅读断言中实际值和期望值，再实现最简单的正确逻辑。单元测试可以访问同一 crate 中的私有函数。独立集成测试放在 tests 目录，只能通过公开 API 操作程序。",
        "对原文和 trim 后的关键词都调用 to_ascii_lowercase，再用 contains 判断。", &[],
        r#"#[cfg(test)]
mod tests {
    #[test]
    fn ascii_search() {
        assert!(super::matches("RustLab", " RUST "));
        assert!(!super::matches("RustLab", "go"));
    }
}
"#,
        r#"fn matches(title: &str, key: &str) -> bool { title.contains(key) }
println!("仅用 contains 会得到 {}", matches("RustLab", "rust"));"#,
        "fn matches(title: &str, key: &str) -> bool",
        "title.to_ascii_lowercase().contains(&key.trim().to_ascii_lowercase())",
        r#"println!("{}", matches("阅读 Rust 书籍", " rust "));"#,
        r#"assert!(matches("RustLab", " RUST "));
assert!(matches("阅读 Rust", "阅读"));
assert!(matches("任意", "  "));
assert!(!matches("Read", "reader"));"#));

    let mut docs = unit(
        7,
        9,
        "集成测试、文档测试与发布准备",
        "阅读 src/lib.rs 中的公开接口和 tests/public_api.rs 中的集成测试。调用公开函数，只为未完成任务生成提醒，格式为“提醒：标题”。",
        "库文档的 Rust 代码块可由 cargo test --doc 自动测试。运行 mise exec -- cargo doc --no-deps 生成文档。对外发布前检查名称、许可、README 和被打包文件，用 cargo package --list 检查清单，再按需在独立可发布包内执行 cargo publish --dry-run。本课无需发布到外部。",
        "用 taskflow_07_09::needs_reminder(done) 判断是否需要提醒。Cargo 会把库名中的连字符转换为下划线。",
        &[],
        "",
        r#"println!("需要提醒：{}", taskflow_07_09::needs_reminder(false));"#,
        "fn reminder(title: &str, done: bool) -> Option<String>",
        r#"taskflow_07_09::needs_reminder(done).then(|| format!("提醒：{title}"))"#,
        r#"println!("{:?}", reminder("提交代码", false));"#,
        r#"assert_eq!(reminder("代码评审", false).as_deref(), Some("提醒：代码评审"));
assert_eq!(reminder("已提交", true), None);"#,
    );
    docs.files.insert("src/lib.rs".into(), "/// 判断是否还应提醒用户。\n///\n/// ~~~rust\n/// assert!(taskflow_07_09::needs_reminder(false));\n/// ~~~\npub fn needs_reminder(done: bool) -> bool { !done }\n".into());
    docs.files.insert("tests/public_api.rs".into(), "#[test]\nfn completed_task_is_silent() {\n    assert!(!taskflow_07_09::needs_reminder(true));\n}\n".into());
    out.push(docs);

    out.push(unit(7,10, "阶段考核 · TaskFlow 命令行检索",
        "实现 select。命令行接受零到两个参数，依次为 --all、--open 或 --done 中的一种状态，以及可选关键词。默认全部显示，保留原顺序，忽略 ASCII 大小写。状态无效或参数过多时返回错误。",
        "程序入口负责读参数和写终端，业务函数只处理借用的数据。先运行示例观察参数。在工作台参数区第一行填 --open，第二行填 Rust，或在 PowerShell 中执行 mise exec -- cargo run -- --open Rust。用迭代器按状态和关键词筛选，最后返回标题切片，避免复制整份数据。",
        "先检查参数个数，使用 args.first() 与 args.get(1) 获取默认值。通过 matches! 校验状态，再对 tasks.iter() 过滤并收集。", &[],
        "struct Task { title: String, done: bool }\n",
        r#"let args: Vec<String> = std::env::args().skip(1).collect();
println!("收到 {} 个参数：{args:?}", args.len());"#,
        "fn select<'a>(tasks: &'a [Task], args: &[String]) -> Result<Vec<&'a str>, &'static str>",
        r#"if args.len() > 2 { return Err("参数过多"); }
let mode = args.first().map(String::as_str).unwrap_or("--all");
if !matches!(mode, "--all" | "--open" | "--done") { return Err("未知状态"); }
let key = args.get(1).map(|s| s.to_ascii_lowercase()).unwrap_or_default();
Ok(tasks.iter()
    .filter(|t| mode == "--all" || t.done == (mode == "--done"))
    .filter(|t| t.title.to_ascii_lowercase().contains(&key))
    .map(|t| t.title.as_str())
    .collect())"#,
        r#"let tasks = [
    Task { title: "阅读 Rust".into(), done: false },
    Task { title: "提交周报".into(), done: true },
    Task { title: "Rust 测试".into(), done: true },
];
let args: Vec<String> = std::env::args().skip(1).collect();
match select(&tasks, &args) {
    Ok(rows) => for row in rows { println!("{row}"); },
    Err(message) => eprintln!("{message}，用法：taskflow [--all|--open|--done] [关键词]"),
}"#,
        r#"let tasks = [
    Task { title: "Rust 1".into(), done: true },
    Task { title: "写作".into(), done: false },
    Task { title: "rust 2".into(), done: false },
];
assert_eq!(select(&tasks, &[]).unwrap(), ["Rust 1", "写作", "rust 2"]);
assert_eq!(select(&tasks, &["--open".into(), "RUST".into()]).unwrap(), ["rust 2"]);
assert_eq!(select(&tasks, &["--done".into()]).unwrap(), ["Rust 1"]);
assert_eq!(select(&tasks, &["--all".into(), "作".into()]).unwrap(), ["写作"]);
assert!(select(&tasks, &["--bad".into()]).is_err());
assert!(select(&tasks, &["--all".into(), "".into(), "".into()]).is_err());
assert!(select(&[], &[]).unwrap().is_empty());"#));
}
