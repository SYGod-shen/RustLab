//! Runnable examples and progressively harder exercises for stages 8 through 12.
use crate::Lesson;

const TOKIO: &str = "tokio = { version = \"1\", features = [\"full\"] }\n";
const SERDE: &str = "serde = { version = \"1\", features = [\"derive\"] }\nserde_json = \"1\"\n";
const WEB: &str = "axum = \"0.8\"\ntower = { version = \"0.5\", features = [\"util\"] }\n";
const SQL: &str = "sqlx = { version = \"0.8.6\", default-features = false, features = [\"runtime-tokio\", \"sqlite\"] }\n";

pub(crate) fn lessons() -> Vec<Lesson> {
    let mut out = Vec::with_capacity(50);
    concurrency(&mut out);
    asynchronous(&mut out);
    advanced(&mut out);
    web(&mut out);
    taskflow(&mut out);
    out
}

fn indent(source: &str) -> String {
    source.lines().map(|line| format!("    {line}\n")).collect()
}

// Keep the runnable demo separate from the learner's editable function. The
// starter and solution share the signature, helpers, entry point and tests.
#[allow(clippy::too_many_arguments)]
fn unit(
    stage: u8,
    number: u8,
    title: &str,
    goal: &str,
    theory: &str,
    hint: &str,
    dependencies: &[&str],
    prelude: &str,
    demo: &str,
    signature: &str,
    body: &str,
    call: &str,
    checks: &str,
) -> Lesson {
    let is_async = dependencies.contains(&TOKIO);
    let (main, test) = if is_async {
        (
            "#[tokio::main]\nasync fn main()",
            "#[tokio::test]\nasync fn verify()",
        )
    } else {
        ("fn main()", "#[test]\nfn verify()")
    };
    let run = |code: &str| format!("{main} {{\n{}}}\n", indent(code));
    let task = |answer: &str| {
        format!(
            "{prelude}\n{signature} {{\n{}}}\n\n{}",
            indent(answer),
            run(call)
        )
    };
    let mut lesson = Lesson::new(
        stage,
        number,
        title,
        goal,
        theory,
        &format!("{prelude}\n{}", run(demo)),
        &task("todo!()"),
        &task(body),
        &format!("{test} {{\n{}}}", indent(checks)),
        hint,
    );
    lesson.deps = dependencies.concat();
    lesson
}

fn concurrency(out: &mut Vec<Lesson>) {
    out.push(unit(8,1, "用 Box 表达递归数据",
        "实现 sum，计算链表中所有整数的和，空链表返回 0。",
        "直接把 Chain 放进自身会让编译器无法确定大小。Box 在当前节点只保存指向下个节点的指针。观察示例打印的第一个节点，再用模式匹配沿共享引用向后走，保留整条链。",
        "用 while let 解构 Link(n, next)，将游标更新为 next.as_ref()。", &[],
        "enum Chain { End, Link(i32, Box<Chain>) }\nuse Chain::*;\n",
        "let chain = Link(3, Box::new(End));\nif let Link(n, _) = &chain { println!(\"首项 {n}\"); }",
        "fn sum(mut node: &Chain) -> i32",
        "let mut total = 0;\nwhile let Link(n, next) = node {\n    total += *n;\n    node = next.as_ref();\n}\ntotal",
        "let chain = Link(3, Box::new(Link(5, Box::new(End))));\nprintln!(\"{}\", sum(&chain));",
        "assert_eq!(sum(&End), 0);\nlet chain = Link(-7, Box::new(Link(4, Box::new(End))));\nassert_eq!(sum(&chain), -3);"));
    out.push(unit(8,2, "Deref、Drop 与资源归还",
        "用 Lease 包装 name，读取字节数并在返回前归还一次。不要直接修改计数器。",
        "Deref 让 Lease 自动借用为 str，Drop 则在值离开作用域时更新计数。示例先显式调用 drop，再试着删掉这一行，观察打印时机。Cell 允许通过共享引用更新一个简单计数。",
        "构造 Lease(name, returned)。最后一行写 lease.len()，作用域结束会自动释放。", &[],
        r#"use std::cell::Cell;
struct Lease<'a>(&'a str, &'a Cell<usize>);
impl std::ops::Deref for Lease<'_> {
    type Target = str;
    fn deref(&self) -> &str { self.0 }
}
impl Drop for Lease<'_> {
    fn drop(&mut self) { self.1.set(self.1.get() + 1); }
}
"#,
        r#"let n = Cell::new(0);
let item = Lease("借阅", &n);
println!("{} 字节，已归还 {}", item.len(), n.get());
drop(item);
println!("已归还 {}", n.get());"#,
        "fn measure(name: &str, returned: &Cell<usize>) -> usize",
        "let lease = Lease(name, returned);\nlease.len()",
        r#"let n = Cell::new(0);
println!("{} 字节", measure("Rust", &n));
println!("归还 {} 次", n.get());"#,
        r#"let n = Cell::new(3);
assert_eq!(measure("中文", &n), 6);
assert_eq!(n.get(), 4);
assert_eq!(measure("", &n), 0);
assert_eq!(n.get(), 5);"#));
    out.push(unit(8,3, "Rc 与 Weak 解除循环引用",
        "实现 subscribe，返回可观察主题但不会延长主题寿命的弱引用。",
        "Rc::clone 只增加强引用计数。若父节点与子节点都强引用对方，两者都无法释放。把回指改成 Weak，用 upgrade 判断主题是否仍然存在。",
        "Rc::downgrade(topic) 接受共享引用。", &[],
        "use std::rc::{Rc, Weak};\n",
        r#"let topic = Rc::new(String::from("通知"));
let other = Rc::clone(&topic);
println!("强引用 {}", Rc::strong_count(&topic));
drop(other);
println!("强引用 {}", Rc::strong_count(&topic));"#,
        "fn subscribe(topic: &Rc<String>) -> Weak<String>", "Rc::downgrade(topic)",
        r#"let topic = Rc::new(String::from("作业"));
let watch = subscribe(&topic);
println!("{:?}", watch.upgrade());
drop(topic);
println!("{:?}", watch.upgrade());"#,
        r#"let t = Rc::new(String::from("Rust"));
let w = subscribe(&t);
assert_eq!(Rc::strong_count(&t), 1);
assert!(Rc::ptr_eq(&w.upgrade().unwrap(), &t));
drop(t);
assert!(w.upgrade().is_none());"#));
    out.push(unit(8,4, "RefCell 的运行时借用",
        "实现 try_add，共享清单允许写入时追加标题并返回 true，有借用冲突时保持原样并返回 false。",
        "Rc 负责共享所有权，RefCell 在运行时检查可变借用的独占性。保留示例中的 reader 后尝试再次借用。使用 try_borrow_mut 可以把冲突变成一个可处理的分支。",
        "用 let Ok(mut list) = items.try_borrow_mut() else { return false };。", &[],
        "use std::{cell::RefCell, rc::Rc};\ntype Items = Rc<RefCell<Vec<String>>>;\n",
        r#"let items = Items::default();
let reader = items.borrow();
println!("允许写入 {}", items.try_borrow_mut().is_ok());
drop(reader);
println!("允许写入 {}", items.try_borrow_mut().is_ok());"#,
        "fn try_add(items: &Items, title: String) -> bool",
        "let Ok(mut list) = items.try_borrow_mut() else { return false };\nlist.push(title);\ntrue",
        r#"let items = Items::default();
println!("{}", try_add(&items, "写测试".into()));
println!("{:?}", items.borrow());"#,
        r#"let a = Items::default();
let b = Rc::clone(&a);
let reader = a.borrow();
assert!(!try_add(&b, "X".into()));
drop(reader);
assert!(try_add(&b, "Y".into()));
assert_eq!(a.borrow().as_slice(), ["Y"]);"#));
    out.push(unit(8,5, "作用域线程借用切片",
        "将切片分成两半，在作用域线程中计算一半，当前线程计算另一半，返回总和。",
        "thread::scope 保证作用域内的线程在返回之前结束，所以工作线程可以借用栈上的切片。比较示例中 join 的位置，想一想提前等待会如何影响并行执行。",
        "用 split_at(len / 2) 切分，先 spawn 再算另一半，最后 join。", &[],
        "use std::thread;\n",
        "let data = [5, 2, 9];\nthread::scope(|s| {\n    let job = s.spawn(|| data.iter().max());\n    println!(\"{:?}\", job.join().unwrap());\n});",
        "fn parallel_sum(values: &[i64]) -> i64",
        "let (left, right) = values.split_at(values.len() / 2);\nthread::scope(|s| {\n    let job = s.spawn(|| left.iter().sum::<i64>());\n    let other: i64 = right.iter().sum();\n    job.join().unwrap() + other\n})",
        "println!(\"{}\", parallel_sum(&[1, 2, 3, 4, 5]));",
        "assert_eq!(parallel_sum(&[]), 0);\nassert_eq!(parallel_sum(&[8]), 8);\nassert_eq!(parallel_sum(&[9, -2, 1, 3, 5]), 16);"));
    out.push(unit(8,6, "通道传递与结束信号",
        "把所有标题移入工作线程，依次向通道发送去掉首尾空白的非空标题，收集并返回。",
        "move 将发送端交给工作线程。接收端遍历通道时会等待后续消息，所有发送端销毁后才结束。示例显式释放发送端，练习中可以依靠工作线程退出自动释放。",
        "确保发送端只存在于工作线程中，接收端用 rx.into_iter().collect()。", &[],
        "use std::{sync::mpsc, thread};\n",
        "let (tx, rx) = mpsc::channel();\ntx.send(42).unwrap();\ndrop(tx);\nprintln!(\"{:?}\", rx.into_iter().collect::<Vec<_>>());",
        "fn clean(titles: Vec<String>) -> Vec<String>",
        "let (tx, rx) = mpsc::channel();\nlet job = thread::spawn(move || {\n    for title in titles {\n        let title = title.trim();\n        if !title.is_empty() { tx.send(title.to_owned()).unwrap(); }\n    }\n});\nlet result = rx.into_iter().collect();\njob.join().unwrap();\nresult",
        r#"println!("{:?}", clean(vec!["  读书 ".into(), " ".into()]));"#,
        r#"assert!(clean(vec![]).is_empty());
assert_eq!(clean(vec![" A ".into(), " ".into(), " B".into()]), ["A", "B"]);"#));
    out.push(unit(8,7, "Arc 与 Mutex 共享计数",
        "实现 add_batch，将一批计数累加进共享值。多个工作线程调用后不能丢失更新。",
        "Arc 在多线程中共享所有权，MutexGuard 持有独占访问权。批量计算时可以在锁外先求和，再进入一次临界区，避免在持锁期间做无关工作。",
        "先得到 u64 类型的小计，再通过 *total.lock().unwrap() 更新。", &[],
        "use std::sync::{Arc, Mutex};\ntype Counter = Arc<Mutex<u64>>;\n",
        "let total = Counter::default();\n{ let mut guard = total.lock().unwrap(); *guard += 2; }\nprintln!(\"{}\", total.lock().unwrap());",
        "fn add_batch(total: Counter, values: &[u64])",
        "let delta: u64 = values.iter().sum();\n*total.lock().unwrap() += delta;",
        "let total = Counter::default();\nadd_batch(total.clone(), &[3, 4]);\nprintln!(\"{}\", total.lock().unwrap());",
        "let total = Arc::new(Mutex::new(5));\nstd::thread::scope(|s| {\n    for _ in 0..8 { s.spawn(|| add_batch(total.clone(), &[1, 2])); }\n});\nadd_batch(total.clone(), &[]);\nassert_eq!(*total.lock().unwrap(), 29);"));
    out.push(unit(8,8, "读懂 Send 与 Sync 约束",
        "启动一个线程，借助 Arc 共享满足约束的字符串数据，在线程中按 Unicode 标量值计数并返回句柄。",
        "Send 允许跨线程转移值，Sync 允许跨线程共享引用。将 Arc<T> 移入独立线程，T 需要同时满足 Send 和 Sync，且不能依赖即将结束的局部借用。尝试把示例中的 Arc 换成 Rc，阅读编译器的解释。",
        "用 thread::spawn(move || ...) 返回 JoinHandle，先取出 &T，再转成 &str。", &[],
        "use std::{sync::Arc, thread};\n",
        r#"fn shareable<T: Send + Sync>(_: &T) {}
let name = Arc::new("Rust");
shareable(&name);
println!("{name}");"#,
        "fn count<T: AsRef<str> + Send + Sync + 'static>(value: Arc<T>) -> thread::JoinHandle<usize>",
        "thread::spawn(move || value.as_ref().as_ref().chars().count())",
        r#"let text = Arc::new(String::from("学 Rust"));
println!("{} -> {}", text, count(text.clone()).join().unwrap());"#,
        r#"assert_eq!(count(Arc::new("中文A")).join().unwrap(), 3);
assert_eq!(count(Arc::new(String::new())).join().unwrap(), 0);"#));
    out.push(unit(8,9, "构造 HTTP 响应",
        "根据请求行生成完整响应。GET / HTTP/1.1 返回 200 OK 和“你好”，其他请求返回 404 Not Found 和“missing”。",
        "HTTP/1.1 的状态行和头部使用 CRLF 换行，空行之后才是正文。Content-Length 是正文的字节长度。按示例的格式输出唯一一个头部，正文末尾不加换行。此处只处理给定的请求行。",
        "先用 trim_end 去掉请求行末尾的换行，再用 body.len() 算长度。", &[], "",
        r#"let body = "猫";
println!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}", body.len());"#,
        "fn reply(request_line: &str) -> String",
        r#"let (status, body) = match request_line.trim_end() {
    "GET / HTTP/1.1" => ("200 OK", "你好"),
    _ => ("404 Not Found", "missing"),
};
format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\n\r\n{body}", body.len())"#,
        r#"println!("{}", reply("GET / HTTP/1.1"));"#,
        r#"assert_eq!(reply("GET / HTTP/1.1\r\n"), "HTTP/1.1 200 OK\r\nContent-Length: 6\r\n\r\n你好");
assert_eq!(reply("GET /no HTTP/1.1"), "HTTP/1.1 404 Not Found\r\nContent-Length: 7\r\n\r\nmissing");"#));
    out.push(unit(8,10, "实战 · 多线程 HTTP 服务与退出",
        "实现 serve，接收 limit 个本机连接，每个交给独立线程执行 handle，等待所有线程结束再返回。",
        "示例使用系统分配的空闲端口和一个真实客户端。将串行处理拆成接收、并发处理和回收三个步骤。限制连接总数使程序可重复结束。这里假定客户端只发送演示请求，正式服务会使用专门的 HTTP 库。",
        "遍历 listener.incoming().take(limit)，把线程句柄存入 Vec，循环结束后逐个 join。", &[],
        r#"use std::{io::{Read, Write}, net::{TcpListener, TcpStream}, thread, time::Duration};
fn handle(mut stream: TcpStream) {
    stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    let mut input = [0; 18];
    stream.read_exact(&mut input).unwrap();
    stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok").unwrap();
}
fn probe(run: impl FnOnce(TcpListener, usize) + Send + 'static, count: usize) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let server = thread::spawn(move || run(listener, count));
    for _ in 0..count {
        let mut client = TcpStream::connect(addr).unwrap();
        client.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        client.write_all(b"GET / HTTP/1.1\r\n\r\n").unwrap();
        let mut reply = String::new();
        client.read_to_string(&mut reply).unwrap();
        assert!(reply.ends_with("\r\n\r\nok"));
        println!("{reply}");
    }
    server.join().unwrap();
}
"#,
        "probe(|listener, _| handle(listener.accept().unwrap().0), 1);",
        "fn serve(listener: TcpListener, limit: usize)",
        "let mut workers = Vec::new();\nfor stream in listener.incoming().take(limit) {\n    let socket = stream.unwrap();\n    workers.push(thread::spawn(move || handle(socket)));\n}\nfor worker in workers { worker.join().unwrap(); }",
        "probe(serve, 2);", "probe(serve, 3);\nprobe(serve, 0);"));
}

fn asynchronous(out: &mut Vec<Lesson>) {
    out.push(unit(9,1, "Future 何时执行",
        "实现 visit，每次真正执行时将 Cell 加一并返回新值。观察仅创建 Future 时计数是否变化。",
        "调用 async fn 会创建一个 Future。执行器轮询它之后，函数体才开始运行。示例丢弃一个从未等待的 Future，再等待另一个，比较输出。Tokio 的 main 宏负责创建运行时。",
        "使用 get 读取当前值，set 写入新值，最后返回新值。", &[TOKIO],
        "use std::cell::Cell;\n",
        r#"let n = Cell::new(0);
let pending = async { n.set(5) };
println!("等待前 {}", n.get());
drop(pending);
async { n.set(2) }.await;
println!("等待后 {}", n.get());"#,
        "async fn visit(n: &Cell<u32>) -> u32",
        "n.set(n.get() + 1);\nn.get()",
        r#"let n = Cell::new(0);
let task = visit(&n);
println!("{} -> {}", n.get(), task.await);"#,
        "let n = Cell::new(7);\nlet pending = visit(&n);\nassert_eq!(n.get(), 7);\nassert_eq!(pending.await, 8);\nassert_eq!(visit(&n).await, 9);\nassert_eq!(n.get(), 9);"));
    out.push(unit(9,2, "串联异步操作与错误",
        "依次查询两个编号的价格，返回总价。任一编号不存在时原样返回错误。",
        "调用方先 await 得到 Result，再用 ? 提前返回错误。异步函数在等待时可以让出执行权。示例中的 yield_now 模拟一次挂起，不需要访问外部服务。",
        "price(id).await? 的顺序很重要，? 作用于等待后的 Result。", &[TOKIO],
        r#"async fn price(id: u8) -> Result<u32, &'static str> {
    tokio::task::yield_now().await;
    match id { 1 => Ok(12), 2 => Ok(7), _ => Err("未找到商品") }
}
"#,
        "for id in [1, 3] { println!(\"{:?}\", price(id).await); }",
        "async fn total(a: u8, b: u8) -> Result<u32, &'static str>",
        "Ok(price(a).await? + price(b).await?)",
        "println!(\"{:?}\", total(1, 2).await);",
        r#"assert_eq!(total(2, 1).await, Ok(19));
assert_eq!(total(0, 2).await, Err("未找到商品"));
assert_eq!(total(1, 9).await, Err("未找到商品"));"#));
    out.push(unit(9,3, "用 join! 等待多路结果",
        "用 tokio::join! 并发读取两个栏目，按传入顺序拼成“栏目A | 栏目B”。",
        "join! 在同一个任务里交替轮询多个 Future，结果元组与参数顺序一致。若其中一个分支长时间阻塞线程，其他分支也会受影响。试着交换参数观察返回顺序。",
        "传进去的是尚未等待的 fetch(a) 和 fetch(b)。", &[TOKIO],
        r#"async fn fetch(section: &str) -> String {
    tokio::task::yield_now().await;
    format!("栏目{section}")
}
"#,
        r#"let pair = tokio::join!(fetch("二"), fetch("一"));
println!("{pair:?}");"#,
        "async fn page(a: &str, b: &str) -> String",
        r#"let (first, second) = tokio::join!(fetch(a), fetch(b));
format!("{first} | {second}")"#,
        r#"println!("{}", page("A", "B").await);"#,
        r#"assert_eq!(page("B", "A").await, "栏目B | 栏目A");
assert_eq!(page("甲", "甲").await, "栏目甲 | 栏目甲");"#));
    out.push(unit(9,4, "spawn 与任务所有权",
        "把传入的 String 移入独立任务，返回统计其非空白字符数的 JoinHandle。",
        "异步任务可能在调用者结束后继续运行。async move 让任务拥有捕获的数据。等待 JoinHandle 得到的是 Result，任务取消或崩溃时会产生 JoinError。",
        "在 tokio::spawn(async move { ... }) 里用 chars().filter(...).count()。", &[TOKIO],
        "use tokio::task::JoinHandle;\n",
        r#"let name = String::from("小林");
let task: JoinHandle<_> = tokio::spawn(async move { format!("你好，{name}") });
println!("{}", task.await.unwrap());"#,
        "fn count_text(text: String) -> JoinHandle<usize>",
        "tokio::spawn(async move { text.chars().filter(|c| !c.is_whitespace()).count() })",
        r#"println!("{}", count_text("学 Rust".into()).await.unwrap());"#,
        r#"assert_eq!(count_text("你好 A\nB".into()).await.unwrap(), 4);
assert_eq!(count_text(" \t".into()).await.unwrap(), 0);"#));
    out.push(unit(9,5, "有界通道与背压",
        "尝试立即发送编号，成功返回 Ok(())。队列已满或接收端关闭时，返回携带原编号的 Err。",
        "通道容量限制了积压工作量。send().await 会等待空间，try_send 则把失败和未发送的值立即交回调用方。示例向容量为 1 的通道连续写入两次。",
        "把 try_send 的错误用 map_err 转成 err.into_inner()。", &[TOKIO],
        "use tokio::sync::mpsc;\n",
        "let (tx, _rx) = mpsc::channel(1);\ntx.send(10).await.unwrap();\nprintln!(\"{:?}\", tx.try_send(20));",
        "fn offer(tx: &mpsc::Sender<u32>, id: u32) -> Result<(), u32>",
        "tx.try_send(id).map_err(|err| err.into_inner())",
        "let (tx, mut rx) = mpsc::channel(1);\nprintln!(\"{:?}\", offer(&tx, 9));\nprintln!(\"{:?}\", rx.recv().await);",
        "let (tx, mut rx) = mpsc::channel(1);\nassert_eq!(offer(&tx, 2), Ok(()));\nassert_eq!(offer(&tx, 7), Err(7));\nassert_eq!(rx.recv().await, Some(2));\ndrop(rx);\nassert_eq!(offer(&tx, 8), Err(8));"));
    out.push(unit(9,6, "为等待设置时限",
        "在 30 毫秒内等待给定 Future，完成就返回 Some(结果)，超时返回 None。",
        "timeout 同时观察计时器和内部 Future。超时会放弃继续等待。只有内部任务愿意让出执行权，执行器才有机会检查时间。示例用 pending 模拟一直没有结果的请求。",
        "用 tokio::time::timeout(Duration::from_millis(30), work).await.ok()。", &[TOKIO],
        "use std::{future::{self, Future}, time::Duration};\nuse tokio::time::timeout;\n",
        "let result = timeout(Duration::from_millis(5), future::pending::<()>()).await;\nprintln!(\"已超时 {}\", result.is_err());",
        "async fn within(work: impl Future<Output = u32>) -> Option<u32>",
        "timeout(Duration::from_millis(30), work).await.ok()",
        "println!(\"{:?}\", within(async { 42 }).await);",
        "assert_eq!(within(future::ready(7)).await, Some(7));\nassert_eq!(within(future::pending()).await, None);"));
    out.push(unit(9,7, "select! 与取消信号",
        "同时等待一次性停止信号和队列。停止、停止通道关闭或队列结束返回 None，否则返回消息。两者同时就绪时优先停止。",
        "select! 只执行一个完成分支，其余分支的 Future 会被丢弃。默认就绪顺序带随机性。此处要求固定优先级，用 biased 将取消分支放在前面。接收通道的 recv 可以被安全取消。",
        "停止分支用 _ = stop => None，消息分支直接返回 rx.recv() 的结果。", &[TOKIO],
        "use tokio::sync::{mpsc, oneshot};\n",
        r#"let (tx, stop) = oneshot::channel();
tx.send(()).unwrap();
let state = tokio::select! {
    biased;
    _ = stop => "已停止",
    _ = async {} => "继续",
};
println!("{state}");"#,
        "async fn next(stop: oneshot::Receiver<()>, rx: &mut mpsc::Receiver<u8>) -> Option<u8>",
        "tokio::select! {\n    biased;\n    _ = stop => None,\n    item = rx.recv() => item,\n}",
        "let (_tx, stop) = oneshot::channel();\nlet (send, mut rx) = mpsc::channel(1);\nsend.send(3).await.unwrap();\nprintln!(\"{:?}\", next(stop, &mut rx).await);",
        "let (cancel, stop) = oneshot::channel();\nlet (send, mut rx) = mpsc::channel(1);\nsend.send(8).await.unwrap();\ncancel.send(()).unwrap();\nassert_eq!(next(stop, &mut rx).await, None);\nlet (_keep, stop) = oneshot::channel();\nassert_eq!(next(stop, &mut rx).await, Some(8));\ndrop(send);\nlet (_keep, stop) = oneshot::channel();\nassert_eq!(next(stop, &mut rx).await, None);"));
    out.push(unit(9,8, "按需消费异步 Stream",
        "把输入转换为流，只保留正数并按原顺序取前 3 个，返回收集后的向量。",
        "Future 产生一个最终值，Stream 可以陆续给出多个元素。next().await 返回 None 时流已结束。示例逐项读取，练习改成组合 filter、take 和 collect。先截断再过滤会怎样？",
        "使用 tokio_stream::iter(values)，filter 的参数是元素的引用。", &[TOKIO,"tokio-stream = \"0.1\"\n"],
        "use tokio_stream::{self as stream, StreamExt};\n",
        "let mut s = stream::iter([2, 3, 4]).map(|v| v * v);\nwhile let Some(n) = s.next().await { println!(\"{n}\"); }",
        "async fn positive(values: Vec<i32>) -> Vec<i32>",
        "stream::iter(values).filter(|n| *n > 0).take(3).collect().await",
        "println!(\"{:?}\", positive(vec![0, 4, -1, 3, 2, 8]).await);",
        "assert_eq!(positive(vec![-1, 2, 0, 4, 4, 9]).await, [2, 4, 4]);\nassert!(positive(vec![-1, 0]).await.is_empty());"));
    out.push(unit(9,9, "用 JoinSet 管理动态任务",
        "每个字符串创建一个任务，统计其字节数，回收所有任务后对长度从小到大排序。",
        "任务数量由输入决定时，JoinSet 可以在运行中加入任务。join_next 按完成顺序返回，不能依赖调度顺序。示例展示回收过程，练习中排序让结果可重复。",
        "循环调用 jobs.spawn(async move { ... })，再用 while let Some(result) = jobs.join_next().await 取出结果。", &[TOKIO],
        "use tokio::task::JoinSet;\n",
        "let mut jobs = JoinSet::new();\nfor n in 1..=3 { jobs.spawn(async move { n * n }); }\nwhile let Some(value) = jobs.join_next().await { println!(\"{}\", value.unwrap()); }",
        "async fn sizes(inputs: Vec<String>) -> Vec<usize>",
        "let mut jobs = JoinSet::new();\nfor text in inputs { jobs.spawn(async move { text.len() }); }\nlet mut lengths = Vec::new();\nwhile let Some(n) = jobs.join_next().await { lengths.push(n.unwrap()); }\nlengths.sort_unstable();\nlengths",
        r#"println!("{:?}", sizes(vec!["Rust".into(), "猫".into()]).await);"#,
        r#"assert_eq!(sizes(vec!["猫".into(), "".into(), "A".into(), "A".into()]).await, [0, 1, 1, 3]);
assert!(sizes(vec![]).await.is_empty());"#));
    out.push(unit(9,10, "实战 · 异步读取日志",
        "从异步输入逐行提取以“ERROR ”开头的消息，去掉该前缀并保留顺序，遇到 I/O 错误直接返回。",
        "一次读取可能只拿到半行。BufReader 可以聚合片段，lines 负责识别换行和文件末尾。示例用内存双工流模拟分段写入。练习接收任意实现 AsyncRead + Unpin 的输入。",
        "let mut lines = BufReader::new(input).lines()，用 next_line().await? 和 strip_prefix。", &[TOKIO],
        "use tokio::io::{self, AsyncBufReadExt, AsyncRead, AsyncWriteExt, BufReader};\n",
        r#"let (mut writer, reader) = io::duplex(64);
writer.write_all(b"ERR").await.unwrap();
writer.write_all(b"OR timeout\n").await.unwrap();
drop(writer);
println!("{:?}", BufReader::new(reader).lines().next_line().await);"#,
        "async fn errors(input: impl AsyncRead + Unpin) -> io::Result<Vec<String>>",
        r#"let mut lines = BufReader::new(input).lines();
let mut result = Vec::new();
while let Some(line) = lines.next_line().await? {
    if let Some(text) = line.strip_prefix("ERROR ") { result.push(text.to_owned()); }
}
Ok(result)"#,
        r#"let data = "INFO ready\nERROR 连接中断\n";
println!("{:?}", errors(data.as_bytes()).await.unwrap());"#,
        r#"let data = b"ERROR bad\r\nINFO a\nXERROR skip\nERROR last";
assert_eq!(errors(&data[..]).await.unwrap(), ["bad", "last"]);
assert!(errors(&[255u8][..]).await.is_err());"#));
}

fn advanced(out: &mut Vec<Lesson>) {
    out.push(unit(10,1, "解构、范围绑定与守卫",
        "实现 classify，封禁用户优先返回 blocked，未封禁且分数 90 到 100 返回 gold，其余有效分数返回 normal，无分数或超过 100 返回 invalid。",
        "match 从上到下匹配。@ 可在模式限定范围的同时绑定值，守卫则对已绑定值附加判断。示例演示这两种写法。试着把兜底分支放在最前面，观察不可达模式提示。",
        "匹配 (blocked, score) 元组，把封禁分支放在最前面，再区分 Some(90..=100) 与 Some(0..=89)。", &[], "",
        r#"for score in [Some(87), Some(130), None] {
    match score {
        Some(n @ 0..=100) if n >= 60 => println!("通过，分数 {n}"),
        Some(0..=59) => println!("重试"),
        _ => println!("无效记录"),
    }
}"#,
        "fn classify(blocked: bool, score: Option<u8>) -> &'static str",
        r#"match (blocked, score) {
    (true, _) => "blocked",
    (_, Some(90..=100)) => "gold",
    (_, Some(0..=89)) => "normal",
    _ => "invalid",
}"#,
        r#"println!("{}", classify(false, Some(92)));"#,
        r#"assert_eq!(classify(true, None), "blocked");
assert_eq!(classify(false, Some(90)), "gold");
assert_eq!(classify(false, Some(89)), "normal");
assert_eq!(classify(false, Some(101)), "invalid");
assert_eq!(classify(false, None), "invalid");"#));
    out.push(unit(10,2, "trait 对象实现可组合规则",
        "实现 allowed，让任务标题通过所有动态规则才返回 true。规则集合为空时允许任意标题。",
        "不同类型可以实现同一行为接口。Box<dyn Rule> 让不同大小的规则在同一个集合中共存，调用时根据实际对象动态分派。试着增加一个禁止换行的规则，不必修改调用者。",
        "在 rules.iter() 上调用 all，为每个对象调用 accepts。", &[],
        r#"trait Rule { fn accepts(&self, title: &str) -> bool; }
struct NotBlank;
struct Limit(usize);
impl Rule for NotBlank {
    fn accepts(&self, title: &str) -> bool { !title.trim().is_empty() }
}
impl Rule for Limit {
    fn accepts(&self, title: &str) -> bool { title.chars().count() <= self.0 }
}
"#,
        r#"let rules: Vec<Box<dyn Rule>> = vec![Box::new(NotBlank), Box::new(Limit(3))];
for rule in rules { println!("{}", rule.accepts("写测试用例")); }"#,
        "fn allowed(title: &str, rules: &[Box<dyn Rule>]) -> bool",
        "rules.iter().all(|rule| rule.accepts(title))",
        r#"println!("{}", allowed("复习", &[Box::new(Limit(2))]));"#,
        r#"let rules: Vec<Box<dyn Rule>> = vec![Box::new(NotBlank), Box::new(Limit(2))];
assert!(allowed("复习", &rules));
assert!(!allowed("   ", &rules));
assert!(!allowed("写测试", &rules));
assert!(allowed("", &[]));"#));
    out.push(unit(10,3, "关联类型与自定义迭代器",
        "为 Countdown 实现 Iterator 的 next，依次返回当前数到 1，归零后始终返回 None。",
        "Iterator 的关联类型 Item 指定每次产出的元素类型。实现 next 后，标准库提供的 map、take、collect 就都能使用。示例用 from_fn 展示如何把状态保留在闭包中。",
        "在零值分支提前返回，其他情况先保存旧值，再自减。", &[],
        "struct Countdown(u8);\n",
        r#"let mut n = 0;
let steps = std::iter::from_fn(move || { n += 1; Some(n) });
println!("{:?}", steps.take(3).collect::<Vec<_>>());"#,
        "impl Iterator for Countdown",
        "type Item = u8;\nfn next(&mut self) -> Option<u8> {\n    if self.0 == 0 { return None; }\n    let value = self.0;\n    self.0 -= 1;\n    Some(value)\n}",
        "println!(\"{:?}\", Countdown(3).collect::<Vec<_>>());",
        "assert_eq!(Countdown(4).collect::<Vec<_>>(), [4, 3, 2, 1]);\nlet mut empty = Countdown(0);\nassert_eq!(empty.next(), None);\nassert_eq!(empty.next(), None);"));
    // Preserve the required associated type and method signature in the editor.
    let iter = out.last_mut().unwrap();
    iter.starter = iter.starter.replace(
        "    todo!()",
        "    type Item = u8;\n    fn next(&mut self) -> Option<u8> { todo!() }",
    );
    out.push(unit(10,4, "新类型和运算符重载",
        "给 Millis 实现 Add，两个时间间隔相加仍得到 Millis。溢出时将结果限制为 u32::MAX。",
        "类型别名能提高可读性，新类型还能阻止单位混用。实现 Add 时，Output 关联类型决定加法结果的类型。示例先读取内部数字，练习将加法封装到类型内部。",
        "使用 self.0.saturating_add(rhs.0)，再包装成 Self。", &[],
        "#[derive(Debug, PartialEq)]\nstruct Millis(u32);\n",
        "let duration = Millis(250);\nprintln!(\"{} 毫秒\", duration.0);",
        "impl std::ops::Add for Millis",
        "type Output = Self;\nfn add(self, rhs: Self) -> Self { Self(self.0.saturating_add(rhs.0)) }",
        "println!(\"{:?}\", Millis(300) + Millis(450));",
        "assert_eq!(Millis(20) + Millis(22), Millis(42));\nassert_eq!(Millis(u32::MAX) + Millis(1), Millis(u32::MAX));"));
    let duration = out.last_mut().unwrap();
    duration.starter = duration.starter.replace(
        "    todo!()",
        "    type Output = Self;\n    fn add(self, rhs: Self) -> Self { todo!() }",
    );
    out.push(unit(10,5, "返回闭包与函数指针",
        "实现 formatter，返回可多次调用的闭包，输出“前缀: 编号”。前缀在函数返回后仍须可用。",
        "普通函数和不捕获环境的闭包可以转换成 fn 指针。捕获字符串的闭包还要保存环境，使用 impl Fn 隐藏它的具体类型。示例先把函数作为参数传给另一个函数。",
        "写 move |id| format!(...)，在格式化时借用前缀。", &[], "",
        r#"fn apply(f: fn(u32) -> u32, id: u32) -> u32 { f(id) }
fn next(n: u32) -> u32 { n + 1 }
println!("{}", apply(next, 7));"#,
        "fn formatter(prefix: String) -> impl Fn(u32) -> String",
        r#"move |id| format!("{prefix}: {id}")"#,
        r#"let label = formatter("任务".into());
println!("{}", label(8));"#,
        r#"let f = formatter("ID".into());
assert_eq!(f(0), "ID: 0");
assert_eq!(f(42), "ID: 42");"#));
    // An opaque return type must be inferable even before the exercise is solved.
    let fmt = out.last_mut().unwrap();
    fmt.starter = fmt
        .starter
        .replace("    todo!()", "    move |_id| -> String { todo!() }");
    out.push(Lesson::new(10,6, "声明宏与重复匹配",
        "实现 labels!，接受零个或多个逗号分隔的表达式，允许尾逗号，依次转换为 Vec<String>。",
        "macro_rules! 匹配输入的语法结构，再把匹配到的片段展开为代码。示例用 expr 接受单个表达式。练习改用重复模式，并保证每个输入表达式只求值一次。",
        r#"macro_rules! label {
    ($value:expr) => { format!("[{}]", $value) };
}
fn main() { println!("{}", label!(1 + 2)); }
"#,
        r#"macro_rules! labels {
    ($($value:expr),* $(,)?) => {{ todo!() }};
}
fn main() {
    let tags: Vec<String> = labels!("Rust", 2, true);
    println!("{tags:?}");
}
"#,
        r#"macro_rules! labels {
    ($($value:expr),* $(,)?) => {{
        let result: Vec<String> = vec![$(($value).to_string()),*];
        result
    }};
}
fn main() {
    let tags: Vec<String> = labels!("Rust", 2, true);
    println!("{tags:?}");
}
"#,
        r#"#[test]
fn labels_convert_once() {
    let empty: Vec<String> = labels!();
    assert!(empty.is_empty());
    let mut n = 0;
    let tags: Vec<String> = labels!("A", { n += 1; n }, true,);
    assert_eq!(tags, ["A", "1", "true"]);
    assert_eq!(n, 1);
}"#,
        "用 vec![$(($value).to_string()),*] 重复展开，显式指定空向量的元素类型。"));
    out.push(unit(10,7, "派生过程宏与 Serde 属性",
        "把 JSON 解析成 Settings 并返回 worker_count，缺少该字段时返回默认值 2，类型不匹配或格式错误时保留解析错误。",
        "derive 是过程宏的一种形式。编译时 Serde 根据结构体生成 Deserialize 实现，字段属性控制外部名称和缺省值。先比较示例中 JSON 的 workerCount 和 Rust 的 worker_count，再试着修改默认函数。",
        "向 serde_json::from_str 指定 Settings 类型，用 map 取出字段。", &[SERDE],
        r#"#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    #[serde(default = "default_workers")]
    worker_count: u16,
}
fn default_workers() -> u16 { 2 }
"#,
        r#"let settings: Settings = serde_json::from_str("{\"workerCount\":4}").unwrap();
println!("{settings:?}");"#,
        "fn workers(input: &str) -> serde_json::Result<u16>",
        "serde_json::from_str::<Settings>(input).map(|s| s.worker_count)",
        r#"println!("{:?}", workers("{}"));"#,
        r#"assert_eq!(workers("{}").unwrap(), 2);
assert_eq!(workers("{\"workerCount\":7}").unwrap(), 7);
assert!(workers("{\"workerCount\":false}").is_err());
assert!(workers("oops").is_err());"#));
    out.push(unit(10,8, "unsafe 的边界与安全封装",
        "实现 read，在索引有效时返回对应元素的副本，越界时返回 None。优先用安全 API 完成。",
        "示例先检查边界，再在一个很小的 unsafe 块调用 get_unchecked。注释记录了调用者必须证明的条件。练习用 get 和 copied 达到相同行为，对比哪种写法更易审核。不要在示例中去掉边界检查。",
        "slice.get(index) 返回 Option<&u8>，可以用 copied 复制值。", &[], "",
        r#"let data = [10u8, 20, 30];
for i in 0..=data.len() {
    if i < data.len() {
        // SAFETY: i 在切片范围内，data 在读取期间有效。
        let n = unsafe { *data.get_unchecked(i) };
        println!("{n}");
    }
}"#,
        "fn read(slice: &[u8], index: usize) -> Option<u8>",
        "slice.get(index).copied()",
        "println!(\"{:?}\", read(&[4, 5], 1));",
        "assert_eq!(read(&[5, 8], 1), Some(8));\nassert_eq!(read(&[], 0), None);\nassert_eq!(read(&[7], usize::MAX), None);"));
    out.push(unit(10,9, "FFI 与 C 字符串",
        "实现 byte_len，先构造 CString，再调用已封装的 C 函数。输入包含内部零字节时返回 NulError。",
        "C 接口用结尾零字节标记字符串结束，Rust 字符串则记录长度。CString::new 会拒绝内部零字节，as_ptr 的有效期依赖原对象。观察示例中中文的 UTF-8 字节数，留意 unsafe 块的安全前提。",
        "先 let text = CString::new(input)?，再把 &text 传给 c_len。", &[],
        r#"use std::ffi::{CString, NulError, c_char};
unsafe extern "C" { fn strlen(s: *const c_char) -> usize; }
fn c_len(text: &CString) -> usize {
    // SAFETY: CString 有末尾零字节，且在整个只读调用期间存活。
    unsafe { strlen(text.as_ptr()) }
}
"#,
        r#"let s = CString::new("你好").unwrap();
println!("C strlen 返回 {}", c_len(&s));"#,
        "fn byte_len(input: &str) -> Result<usize, NulError>",
        "let text = CString::new(input)?;\nOk(c_len(&text))",
        r#"println!("{:?}", byte_len("Rust"));"#,
        r#"assert_eq!(byte_len("").unwrap(), 0);
assert_eq!(byte_len("你好").unwrap(), 6);
assert!(byte_len("a\0b").is_err());"#));
    out.push(unit(10,10, "性能测量与减少分配",
        "实现 count_open，不创建中间 Vec，统计以“TODO ”开头的行。验证结果后再比较耗时。",
        "示例先收集再计数。练习保留惰性迭代，直接计数。使用同一份输入在 release 构建下重复测量，观察内存分配与运行时间。black_box 能减少优化器省略计算的机会。用采样分析器定位热点，避免用一次运行时间判断优劣。",
        "使用 text.lines().filter(...).count()。不要把时间阈值写入正确性测试。", &[],
        r#"use std::{hint::black_box, time::Instant};
fn measure(count: impl Fn(&str) -> usize) {
    let input = "TODO 学习\nDONE 提交\n".repeat(10_000);
    let start = Instant::now();
    let n = black_box(count(black_box(&input)));
    println!("待办 {n}，耗时 {:?}", start.elapsed());
}
"#,
        r#"measure(|text| {
    let tasks: Vec<_> = text.lines().filter(|line| line.starts_with("TODO ")).collect();
    tasks.len()
});"#,
        "fn count_open(text: &str) -> usize",
        r#"text.lines().filter(|line| line.starts_with("TODO ")).count()"#,
        "measure(count_open);",
        r#"assert_eq!(count_open("TODO 一\r\nDONE 二\nTODO 三"), 2);
assert_eq!(count_open("XTODO a\nTODO\n"), 0);
assert_eq!(count_open(""), 0);"#));
}

const HTTP_DEMO: &str = r#"use axum::{body::{Body, to_bytes}, http::{Request, StatusCode}, Router, routing::get};
use tower::ServiceExt;

// 用真实路由处理内存中的 HTTP 请求，测试无需占用固定端口。
async fn send(app: Router, method: &str, uri: &str, input: &str) -> (StatusCode, String) {
    let request = Request::builder().method(method).uri(uri)
        .header("content-type", "application/json")
        .body(Body::from(input.to_owned())).unwrap();
    let response = app.oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 65_536).await.unwrap();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}
"#;

const DB_DEMO: &str = r#"use sqlx::{SqlitePool, sqlite::SqlitePoolOptions};
async fn database() -> SqlitePool {
    // 内存库按连接隔离，练习中共用一个连接。
    let pool = SqlitePoolOptions::new().max_connections(1)
        .connect("sqlite::memory:").await.unwrap();
    sqlx::query("CREATE TABLE tasks(id INTEGER PRIMARY KEY, title TEXT NOT NULL, done INTEGER NOT NULL DEFAULT 0)")
        .execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO tasks(title) VALUES ('阅读'), ('实验')")
        .execute(&pool).await.unwrap();
    pool
}
"#;

fn web(out: &mut Vec<Lesson>) {
    out.push(unit(11,1, "用 Serde 定义任务契约",
        "接收一个任务的 JSON，去掉标题两端空白并保留 done，省略 done 时默认为 false。返回结构化 JSON 值。",
        "API 先把传入的数据反序列化为明确类型，再执行业务逻辑，最后序列化返回。示例用 json! 构造请求对象。试试传入数字标题，观察错误来自哪一步。",
        "用 serde_json::from_str::<Task>(input)? 解析，修改标题后调用 to_value。", &[SERDE],
        r#"use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
#[derive(Deserialize, Serialize)]
struct Task {
    title: String,
    #[serde(default)]
    done: bool,
}
"#,
        r#"let task = Task { title: "练习".into(), done: false };
println!("{}", json!({"task": task}));"#,
        "fn normalize(input: &str) -> serde_json::Result<Value>",
        "let mut task: Task = serde_json::from_str(input)?;\ntask.title = task.title.trim().to_owned();\nserde_json::to_value(task)",
        r#"println!("{:?}", normalize("{\"title\":\" 写代码 \"}"));"#,
        r#"assert_eq!(normalize("{\"title\":\" A \"}").unwrap(), json!({"title":"A","done":false}));
assert_eq!(normalize("{\"title\":\"B\",\"done\":true}").unwrap()["done"], true);
assert!(normalize("{\"title\":7}").is_err());"#));
    out.push(unit(11,2, "Axum 路由与路径参数",
        "注册 GET /tasks/{id}，以 u32 提取 id，返回 task-编号。路径中的编号无效时让框架返回 400。",
        "Router 匹配 HTTP 方法和路径，Path 完成路径参数转换。示例把构造的请求直接发给路由，调试时无需启动监听端口。试着比较不存在的路径和无效编号的响应。",
        "get 的处理器可以写成 |axum::extract::Path(id): axum::extract::Path<u32>| async move { ... }。", &[TOKIO,WEB], HTTP_DEMO,
        r#"let app = Router::new().route("/health", get(|| async { "ok" }));
println!("{:?}", send(app, "GET", "/health", "").await);"#,
        "fn router() -> Router",
        r#"use axum::extract::Path;
Router::new().route("/tasks/{id}", get(|Path(id): Path<u32>| async move {
    format!("task-{id}")
}))"#,
        r#"println!("{:?}", send(router(), "GET", "/tasks/7", "").await);"#,
        r#"assert_eq!(send(router(), "GET", "/tasks/42", "").await, (StatusCode::OK, "task-42".into()));
assert_eq!(send(router(), "GET", "/tasks/x", "").await.0, StatusCode::BAD_REQUEST);
assert_eq!(send(router(), "GET", "/other", "").await.0, StatusCode::NOT_FOUND);"#));
    let filter = format!(
        "{HTTP_DEMO}\n{}",
        r#"use axum::extract::Query;
#[derive(serde::Deserialize)]
struct Filter { done: Option<bool> }
"#
    );
    out.push(unit(11,3, "Query 提取可选筛选条件",
        "实现 GET /tasks 的处理器，done=true 返回 done，false 返回 open，省略 done 返回 all。",
        "路径参数通常指向资源，查询参数则限定结果集合。将字段声明为 Option<bool> 能区分未提供和显式传入 false。示例展示 Axum 自动反序列化的结果。",
        "直接匹配 filter.done 的三个分支。", &[TOKIO,WEB,SERDE], &filter,
        r#"let route = get(|Query(q): Query<Filter>| async move { format!("{:?}", q.done) });
let app = Router::new().route("/tasks", route);
println!("{:?}", send(app, "GET", "/tasks?done=false", "").await);"#,
        "async fn list(Query(filter): Query<Filter>) -> &'static str",
        r#"match filter.done {
    Some(true) => "done",
    Some(false) => "open",
    None => "all",
}"#,
        r#"let app = Router::new().route("/tasks", get(list));
println!("{:?}", send(app, "GET", "/tasks", "").await);"#,
        r#"let app = Router::new().route("/tasks", get(list));
for (uri, expected) in [("/tasks","all"), ("/tasks?done=false","open"), ("/tasks?done=true","done")] {
    assert_eq!(send(app.clone(), "GET", uri, "").await.1, expected);
}
assert_eq!(send(app, "GET", "/tasks?done=bad", "").await.0, StatusCode::BAD_REQUEST);"#));
    let json = format!(
        "{HTTP_DEMO}\n{}",
        r#"use axum::{Json, routing::post};
use serde_json::{Value, json};
#[derive(serde::Deserialize)]
struct NewTask { title: String }
"#
    );
    out.push(unit(11,4, "创建资源与 JSON 响应",
        "POST /tasks 接受标题，返回 201 Created 和包含 title、done 两个字段的 JSON，done 固定为 false。",
        "Json 在提取时消费请求体，因此通常放在处理器的最后一个参数。返回 (StatusCode, Json<T>) 时，框架处理序列化及 Content-Type。试着删掉输入中的 title，观察请求会在哪个环节被拒绝。",
        "用 Json(json!({...})) 创建返回值，配上 StatusCode::CREATED。", &[TOKIO,WEB,SERDE], &json,
        r#"let app = Router::new().route("/tasks", post(|Json(t): Json<NewTask>| async move {
    Json(json!({"received": t.title}))
}));
println!("{:?}", send(app, "POST", "/tasks", "{\"title\":\"复习\"}").await);"#,
        "async fn create(Json(task): Json<NewTask>) -> (StatusCode, Json<Value>)",
        r#"(StatusCode::CREATED, Json(json!({"title": task.title, "done": false})))"#,
        r#"let app = Router::new().route("/tasks", post(create));
println!("{:?}", send(app, "POST", "/tasks", "{\"title\":\"Rust\"}").await);"#,
        r#"let app = Router::new().route("/tasks", post(create));
let (code, text) = send(app.clone(), "POST", "/tasks", "{\"title\":\"练习\"}").await;
assert_eq!(code, StatusCode::CREATED);
assert_eq!(serde_json::from_str::<Value>(&text).unwrap(), json!({"title":"练习","done":false}));
assert_eq!(send(app, "POST", "/tasks", "{}").await.0, StatusCode::UNPROCESSABLE_ENTITY);"#));
    out.push(unit(11,5, "将业务错误映射到 HTTP",
        "校验标题，去掉两端空白后按 Unicode 标量值计数，1 到 20 个返回处理后的标题，其他情况返回 400 和固定错误信息 invalid title。",
        "请求格式合法也可能违反业务规则。处理器可以返回 Result，让成功和失败分支各自转换成响应。客户端据此区分格式问题和业务错误。示例定义一个最小的失败响应。",
        "错误类型是 (StatusCode, &'static str)，长度范围用 (1..=20).contains(...)。", &[TOKIO,WEB,SERDE], &json,
        r#"let app = Router::new().route("/tasks", post(|| async {
    (StatusCode::BAD_REQUEST, "invalid title")
}));
println!("{:?}", send(app, "POST", "/tasks", "{}").await);"#,
        "async fn validate(Json(task): Json<NewTask>) -> Result<String, (StatusCode, &'static str)>",
        r#"let title = task.title.trim();
if !(1..=20).contains(&title.chars().count()) {
    return Err((StatusCode::BAD_REQUEST, "invalid title"));
}
Ok(title.to_owned())"#,
        r#"let app = Router::new().route("/tasks", post(validate));
println!("{:?}", send(app, "POST", "/tasks", "{\"title\":\"   \"}").await);"#,
        r#"let app = Router::new().route("/tasks", post(validate));
let check = |title: &str| json!({"title":title}).to_string();
assert_eq!(send(app.clone(), "POST", "/tasks", &check("  正常  ")).await.1, "正常");
for title in [" ".to_owned(), "字".repeat(21)] {
    assert_eq!(send(app.clone(), "POST", "/tasks", &check(&title)).await,
               (StatusCode::BAD_REQUEST, "invalid title".into()));
}
assert_eq!(send(app, "POST", "/tasks", &check(&"字".repeat(20))).await.0, StatusCode::OK);"#));
    let state = format!(
        "{HTTP_DEMO}\n{}",
        r#"use std::sync::{Arc, atomic::{AtomicUsize, Ordering}};
use axum::extract::State;
type Visits = Arc<AtomicUsize>;
"#
    );
    out.push(unit(11,6, "State 与跨请求共享状态",
        "实现 visit，从注入的共享计数器生成访问序号，返回递增后的数字字符串。独立路由实例的计数互不干扰。",
        "State 从应用中取得共享依赖，克隆 Router 时仍可共享同一个 Arc。计数只需要原子递增，不承担其他数据的发布顺序，因此示例使用 Relaxed。注意 fetch_add 返回旧值。",
        "调用 visits.fetch_add(1, Ordering::Relaxed)，加 1 后转成字符串。", &[TOKIO,WEB], &state,
        r#"let n = Visits::default();
let copy = n.clone();
println!("递增前 {}", copy.fetch_add(1, Ordering::Relaxed));
println!("递增后 {}", n.load(Ordering::Relaxed));"#,
        "async fn visit(State(visits): State<Visits>) -> String",
        "(visits.fetch_add(1, Ordering::Relaxed) + 1).to_string()",
        r#"let app = Router::new().route("/", get(visit)).with_state(Visits::default());
for _ in 0..2 { println!("{:?}", send(app.clone(), "GET", "/", "").await); }"#,
        r#"let router = || Router::new().route("/", get(visit)).with_state(Visits::default());
let app = router();
assert_eq!(send(app.clone(), "GET", "/", "").await.1, "1");
assert_eq!(send(app, "GET", "/", "").await.1, "2");
assert_eq!(send(router(), "GET", "/", "").await.1, "1");"#));
    out.push(unit(11,7, "SQLite、连接池和标量查询",
        "用 SQLx 查询未完成任务数。数据库操作失败时保留 sqlx::Error。",
        "示例创建独立内存数据库，建表并写入两行数据。query_scalar 提取结果行的第一列，fetch_one 适用于 COUNT 这样的单行聚合。观察更新状态后查询结果如何变化。",
        "使用 SELECT COUNT(*) FROM tasks WHERE done = 0，传入 &SqlitePool。", &[TOKIO,SQL], DB_DEMO,
        r#"let pool = database().await;
let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tasks").fetch_one(&pool).await.unwrap();
println!("任务总数 {n}");"#,
        "async fn pending(pool: &SqlitePool) -> sqlx::Result<i64>",
        r#"sqlx::query_scalar("SELECT COUNT(*) FROM tasks WHERE done = 0").fetch_one(pool).await"#,
        "println!(\"{:?}\", pending(&database().await).await);",
        r#"let pool = database().await;
assert_eq!(pending(&pool).await.unwrap(), 2);
sqlx::query("UPDATE tasks SET done=1 WHERE id=1").execute(&pool).await.unwrap();
assert_eq!(pending(&pool).await.unwrap(), 1);
sqlx::query("DROP TABLE tasks").execute(&pool).await.unwrap();
assert!(pending(&pool).await.is_err());"#));
    out.push(unit(11,8, "参数绑定和插入结果",
        "通过绑定参数插入标题，返回新任务的 id，保留输入中的引号和中文。",
        "将 SQL 语句与参数分开传入，数据库驱动负责值的编码。示例按编号读取可选结果。练习改为 INSERT，使用执行结果中的 last_insert_rowid，避免额外查询。",
        "sqlx::query(...).bind(title).execute(pool).await? 返回 SqliteQueryResult。", &[TOKIO,SQL], DB_DEMO,
        r#"let pool = database().await;
let title: Option<String> = sqlx::query_scalar("SELECT title FROM tasks WHERE id=?")
    .bind(2).fetch_optional(&pool).await.unwrap();
println!("{title:?}");"#,
        "async fn insert(pool: &SqlitePool, title: &str) -> sqlx::Result<i64>",
        r#"let result = sqlx::query("INSERT INTO tasks(title) VALUES (?)")
    .bind(title).execute(pool).await?;
Ok(result.last_insert_rowid())"#,
        r#"println!("{:?}", insert(&database().await, "写单测").await);"#,
        r#"let pool = database().await;
let id = insert(&pool, "Sam's 笔记").await.unwrap();
assert_eq!(id, 3);
let value: String = sqlx::query_scalar("SELECT title FROM tasks WHERE id=?")
    .bind(id).fetch_one(&pool).await.unwrap();
assert_eq!(value, "Sam's 笔记");
assert_eq!(insert(&pool, "下一条").await.unwrap(), 4);"#));
    out.push(unit(11,9, "事务提交与回滚",
        "将给定编号的任务全部标记为完成。若任何编号不存在，回滚所有更新并返回 Ok(false)，全部存在则提交并返回 Ok(true)。",
        "一次业务操作可能包含多条 SQL。把它们放在同一事务中，每次用 &mut *tx 取得事务中的连接。示例先删除再回滚，观察数据库中还有多少条记录。注意在单连接池中避免持有事务时再次向池请求连接。",
        "检查每次 execute 的 rows_affected()，为零时 rollback 并提前返回。", &[TOKIO,SQL], DB_DEMO,
        r#"let pool = database().await;
let mut tx = pool.begin().await.unwrap();
sqlx::query("DELETE FROM tasks").execute(&mut *tx).await.unwrap();
tx.rollback().await.unwrap();
let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tasks").fetch_one(&pool).await.unwrap();
println!("回滚后 {n} 条");"#,
        "async fn complete(pool: &SqlitePool, ids: &[i64]) -> sqlx::Result<bool>",
        r#"let mut tx = pool.begin().await?;
for id in ids {
    let result = sqlx::query("UPDATE tasks SET done=1 WHERE id=?")
        .bind(id).execute(&mut *tx).await?;
    if result.rows_affected() == 0 {
        tx.rollback().await?;
        return Ok(false);
    }
}
tx.commit().await?;
Ok(true)"#,
        "println!(\"{:?}\", complete(&database().await, &[1, 2]).await);",
        r#"let pool = database().await;
let count = "SELECT COUNT(*) FROM tasks WHERE done=1";
assert!(!complete(&pool, &[1, 99]).await.unwrap());
assert_eq!(sqlx::query_scalar::<_, i64>(count).fetch_one(&pool).await.unwrap(), 0);
assert!(complete(&pool, &[1, 2]).await.unwrap());
assert_eq!(sqlx::query_scalar::<_, i64>(count).fetch_one(&pool).await.unwrap(), 2);"#));
    let wiring = format!("{HTTP_DEMO}\n{DB_DEMO}\nuse axum::extract::{{Path, State}};\n");
    out.push(unit(11,10, "实战 · 给任务库接上 HTTP",
        "实现 GET /tasks/{id} 的处理器。记录存在时返回标题，不存在时返回 404，数据库错误返回 500。",
        "将 SQLite 连接池作为路由状态注入，用 Path 取得编号。fetch_optional 返回 Result<Option<T>>，外层代表查询是否成功，内层表示是否有记录。示例先把数据库总数接到路由，练习改为查询单条任务。",
        "先 map_err 将数据库错误转为 500，再用 ok_or 将 None 转为 404。", &[TOKIO,WEB,SQL], &wiring,
        r#"let app = Router::new().route("/count", get(|State(db): State<SqlitePool>| async move {
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tasks").fetch_one(&db).await.unwrap();
    n.to_string()
})).with_state(database().await);
println!("{:?}", send(app, "GET", "/count", "").await);"#,
        "async fn show(State(db): State<SqlitePool>, Path(id): Path<i64>) -> Result<String, StatusCode>",
        r#"let title: Option<String> = sqlx::query_scalar("SELECT title FROM tasks WHERE id=?")
    .bind(id).fetch_optional(&db).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
title.ok_or(StatusCode::NOT_FOUND)"#,
        r#"let app = Router::new().route("/tasks/{id}", get(show)).with_state(database().await);
println!("{:?}", send(app, "GET", "/tasks/1", "").await);"#,
        r#"let db = database().await;
let app = Router::new().route("/tasks/{id}", get(show)).with_state(db.clone());
assert_eq!(send(app.clone(), "GET", "/tasks/1", "").await, (StatusCode::OK, "阅读".into()));
assert_eq!(send(app.clone(), "GET", "/tasks/99", "").await.0, StatusCode::NOT_FOUND);
sqlx::query("DROP TABLE tasks").execute(&db).await.unwrap();
assert_eq!(send(app, "GET", "/tasks/1", "").await.0, StatusCode::INTERNAL_SERVER_ERROR);"#));
}

const SETUP: &str = r#"let db = open("sqlite::memory:").await.unwrap();"#;
const SEED: &str = r#"let db = open("sqlite::memory:").await.unwrap();
let _ = create(State(db.clone()), Json(NewTask { title: "复习".into() })).await.unwrap();"#;

// Each step sees the validated implementations from preceding steps as a
// module. The current function alone is editable. Later answers stay out of
// the exported exercise until the corresponding lesson is selected.
fn taskflow(out: &mut Vec<Lesson>) {
    let all = include_str!("../../../courses/advanced/taskflow.rs").replace("\r\n", "\n");
    let mut sections = all.split("// EXERCISE\n");
    let mut completed = sections.next().unwrap().to_owned();
    let mut step = |number: u8,
                    title: &str,
                    goal: &str,
                    theory: &str,
                    hint: &str,
                    demo: &str,
                    setup: &str,
                    run: &str,
                    test: &str| {
        let answer = sections
            .next()
            .expect("missing TaskFlow exercise")
            .trim_end();
        let signature = answer.split_once(" {\n").unwrap().0;
        let prefix = if number >= 9 {
            "mod client;\nmod tasks;\nuse tasks::*;\n"
        } else {
            "mod tasks;\nuse tasks::*;\n"
        };
        let project = |function: &str| {
            if number == 10 {
                let extra = if function.contains("fn select_user") {
                    ""
                } else {
                    "\n\nfn select_user(name: Option<&str>) -> Option<usize> {\n    todo!()\n}"
                };
                format!(
                    "{prefix}mod accounts;\n#[cfg(test)]\nmod access;\n\n{function}{extra}\n\n{}",
                    include_str!("../../../courses/advanced/serve.rs")
                )
            } else {
                let body = indent(&format!("{setup}\n{run}"));
                format!("{prefix}\n{function}\n\n#[tokio::main]\nasync fn main() {{\n{body}}}\n")
            }
        };
        let mut lesson = Lesson::new(
            12,
            number,
            title,
            goal,
            theory,
            &format!(
                "{prefix}\n#[tokio::main]\nasync fn main() {{\n{}}}\n",
                indent(demo)
            ),
            &project(&format!("{signature} {{\n    todo!()\n}}")),
            &project(answer),
            &format!(
                "#[tokio::test]\nasync fn verify() {{\n{}{}}}",
                indent(setup),
                indent(test)
            ),
            hint,
        );
        lesson.deps = [TOKIO, WEB, SERDE, SQL].concat();
        lesson
            .files
            .insert("src/tasks.rs".into(), completed.clone());
        if number >= 2 {
            lesson.files.insert(
                "migrations/001_tasks.sql".into(),
                include_str!("../../../courses/advanced/001_tasks.sql").into(),
            );
        }
        if number >= 9 {
            lesson.files.insert(
                "src/client.rs".into(),
                HTTP_DEMO
                    .replace(", routing::get", "")
                    .replace("async fn send(", "pub async fn send("),
            );
        }
        if number == 10 {
            for (name, content) in [
                (
                    "src/accounts.rs",
                    include_str!("../../../courses/advanced/accounts.rs"),
                ),
                (
                    "src/access.rs",
                    include_str!("../../../courses/advanced/access.rs"),
                ),
                (
                    "tests/http.rs",
                    include_str!("../../../courses/advanced/http.rs"),
                ),
                (
                    "README.md",
                    include_str!("../../../courses/advanced/README.md"),
                ),
                (
                    "Dockerfile",
                    include_str!("../../../courses/advanced/Dockerfile"),
                ),
                (
                    "compose.yaml",
                    include_str!("../../../courses/advanced/compose.yaml"),
                ),
                (".dockerignore", "target\n.git\n*.db*\n.env\n"),
            ] {
                lesson.files.insert(name.into(), content.into());
            }
        }
        completed.push_str(answer);
        completed.push_str("\n\n");
        out.push(lesson);
    };
    step(
        1,
        "TaskFlow · 确定模型和输入规则",
        "实现 clean_title，去掉首尾空白。按 Unicode 标量值计数，1 至 80 个有效，其他情况返回 400 与 invalid title。",
        "从这节开始逐步搭建同一个服务。src/tasks.rs 提供 Task、NewTask、Edit 与统一错误类型 Fault。每节练习都从前面各节的标准实现继续。示例序列化一条任务，观察内部模型与 HTTP 输出的对应关系。",
        "先 trim 再 chars().count()，成功时返回拥有所有权的 String。错误值为 (StatusCode::BAD_REQUEST, \"invalid title\")。",
        r#"let task = Task { id: 1, title: "发布任务".into(), done: false };
println!("{}", serde_json::to_string_pretty(&task).unwrap());"#,
        "",
        r#"println!("{:?}", clean_title("  发版  "));"#,
        r#"assert_eq!(clean_title(" A ").unwrap(), "A");
assert_eq!(clean_title(&"学".repeat(80)).unwrap().chars().count(), 80);
for input in ["  ".to_owned(), "字".repeat(81)] {
    assert_eq!(clean_title(&input).unwrap_err(), (StatusCode::BAD_REQUEST, "invalid title"));
}"#,
    );
    step(
        2,
        "TaskFlow · 初始化持久化存储",
        "实现 open，解析连接串并在文件不存在时创建数据库，使用单连接池执行 migrations/001_tasks.sql，最后返回池。",
        "同一份迁移脚本要兼容第一次建库和再次启动。查看脚本中的 IF NOT EXISTS。示例用纯内存库读取 SQLite 版本，练习接入脚本。最后一课会改用真实文件验证重启后数据仍然存在。",
        "通过 url.parse::<SqliteConnectOptions>()? 和 create_if_missing(true) 建立配置，再用 connect_with。脚本路径为 include_str!(\"../migrations/001_tasks.sql\")。",
        r#"let db = SqlitePool::connect("sqlite::memory:").await.unwrap();
let version: String = sqlx::query_scalar("SELECT sqlite_version()").fetch_one(&db).await.unwrap();
println!("SQLite {version}");"#,
        SETUP,
        r#"let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tasks").fetch_one(&db).await.unwrap();
println!("表已就绪，任务数 {count}");"#,
        r#"sqlx::query("INSERT INTO tasks(title) VALUES ('练习')").execute(&db).await.unwrap();
sqlx::query(include_str!("../migrations/001_tasks.sql")).execute(&db).await.unwrap();
let row: (String, bool) = sqlx::query_as("SELECT title, done FROM tasks").fetch_one(&db).await.unwrap();
assert_eq!(row, ("练习".into(), false));
assert_eq!(db.options().get_max_connections(), 1);"#,
    );
    step(
        3,
        "TaskFlow · 创建任务",
        "实现 create，先校验再写入，返回 201 和完整任务。标题无效时不得写入记录。",
        "用 RETURNING 一次完成插入和结果读取。Task 可由 (i64, String, bool) 元组转换而来。示例演示从行数据到业务对象的转换。注意通过 db_error 统一映射数据库错误。",
        "绑定 clean_title 的结果，query_as 查询 INSERT INTO tasks(title) VALUES (?) RETURNING id, title, done。",
        r#"let row = (1_i64, clean_title(" 写测试 ").unwrap(), false);
println!("{:?}", Task::from(row));"#,
        SETUP,
        r#"let new = NewTask { title: " 写测试 ".into() };
println!("{:?}", create(State(db), Json(new)).await);"#,
        r#"let bad = NewTask { title: " ".into() };
assert_eq!(create(State(db.clone()), Json(bad)).await.unwrap_err().0, StatusCode::BAD_REQUEST);
let good = NewTask { title: " A ".into() };
let (code, Json(task)) = create(State(db.clone()), Json(good)).await.unwrap();
assert_eq!(code, StatusCode::CREATED);
assert_eq!((task.id, task.title, task.done), (1, "A".into(), false));
let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tasks").fetch_one(&db).await.unwrap();
assert_eq!(n, 1);"#,
    );
    step(
        4,
        "TaskFlow · 读取任务列表",
        "实现 list，按 id 从小到大返回全部任务。没有任务时返回空数组。",
        "数据库在缺少 ORDER BY 时不承诺行顺序。示例列出查询到的标题，练习将完整行依次转为 Task。空结果是一个有效列表，应当与查询失败区分开。",
        "用 Vec<(i64, String, bool)> 接收 fetch_all 的结果，遍历时 map(Task::from) 后 collect。",
        r#"let db = open("sqlite::memory:").await.unwrap();
let _ = create(State(db.clone()), Json(NewTask { title: "计划".into() })).await.unwrap();
let names: Vec<String> = sqlx::query_scalar("SELECT title FROM tasks").fetch_all(&db).await.unwrap();
println!("{names:?}");"#,
        SETUP,
        r#"let _ = create(State(db.clone()), Json(NewTask { title: "发布".into() })).await.unwrap();
println!("{:?}", list(State(db)).await.unwrap().0);"#,
        r#"assert!(list(State(db.clone())).await.unwrap().0.is_empty());
for name in ["Z", "A"] {
    let _ = create(State(db.clone()), Json(NewTask { title: name.into() })).await.unwrap();
}
let Json(items) = list(State(db)).await.unwrap();
assert_eq!(items.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["Z", "A"]);
assert_eq!(items[1].id, 2);"#,
    );
    step(
        5,
        "TaskFlow · 区分缺失与故障",
        "根据 Path(id) 实现 find，找不到返回 MISSING，数据库故障使用 db_error，成功返回单条任务。",
        "示例通过列表找到目标，随着数据量增长这种方式会取出不必要的行。练习在 SQL 里按主键筛选。fetch_optional 返回的 None 需要转换成业务错误，数据库异常则走单独分支。",
        "绑定 id，使用 fetch_optional(&db).await.map_err(db_error)?.ok_or(MISSING)?。",
        r#"let db = open("sqlite::memory:").await.unwrap();
let Json(items) = list(State(db)).await.unwrap();
println!("{:?}", items.iter().find(|task| task.id == 1));"#,
        SEED,
        r#"println!("{:?}", find(State(db), Path(1)).await);"#,
        r#"assert_eq!(find(State(db.clone()), Path(1)).await.unwrap().0.title, "复习");
assert_eq!(find(State(db.clone()), Path(2)).await.unwrap_err(), MISSING);
sqlx::query("DROP TABLE tasks").execute(&db).await.unwrap();
assert_eq!(find(State(db), Path(1)).await.unwrap_err().0, StatusCode::INTERNAL_SERVER_ERROR);"#,
    );
    step(
        6,
        "TaskFlow · 用 PUT 替换任务",
        "实现 replace，校验标题后同时替换 title 和 done，返回更新后的记录。无效请求保留原值，编号不存在返回 MISSING。",
        "PUT 接收完整的可编辑字段。重复提交同一请求应得到相同的资源状态。示例把 JSON 解析为 Edit，练习使用参数绑定与 UPDATE ... RETURNING 一次写入并返回。",
        "沿用 find 的可选行处理逻辑，依次绑定处理后的标题、done 和 id。",
        r#"let edit: Edit = serde_json::from_str("{\"title\":\"修订\",\"done\":true}").unwrap();
println!("{}，已完成 {}", edit.title, edit.done);"#,
        SEED,
        r#"let edit = Edit { title: "已复习".into(), done: true };
println!("{:?}", replace(State(db), Path(1), Json(edit)).await);"#,
        r#"let edit = |s: &str| Json(Edit { title: s.into(), done: true });
assert_eq!(replace(State(db.clone()), Path(1), edit(" ")).await.unwrap_err().0, StatusCode::BAD_REQUEST);
assert!(!find(State(db.clone()), Path(1)).await.unwrap().0.done);
for _ in 0..2 {
    let Json(item) = replace(State(db.clone()), Path(1), edit(" 新任务 ")).await.unwrap();
    assert!(item.done);
    assert_eq!(item.title, "新任务");
}
assert_eq!(replace(State(db.clone()), Path(9), edit("A")).await.unwrap_err(), MISSING);
assert!(find(State(db), Path(1)).await.unwrap().0.done);"#,
    );
    step(
        7,
        "TaskFlow · 删除与重复请求",
        "实现 remove，只删除指定编号，成功返回 204，未找到记录返回 MISSING。",
        "数据库执行 DELETE 成功只说明语句执行完毕。业务层还需要检查实际影响的行数。示例演示更新一个不存在的编号，看看影响行数。练习中注意其他任务不应受影响。",
        "DELETE FROM tasks WHERE id=? 绑定编号，检查 execute 的 rows_affected()。",
        r#"let db = open("sqlite::memory:").await.unwrap();
let info = sqlx::query("UPDATE tasks SET done=1 WHERE id=9").execute(&db).await.unwrap();
println!("更新 {} 行", info.rows_affected());"#,
        SEED,
        r#"println!("{:?}", remove(State(db.clone()), Path(1)).await);
println!("{:?}", list(State(db)).await.unwrap().0);"#,
        r#"let _ = create(State(db.clone()), Json(NewTask { title:"保留".into() })).await.unwrap();
assert_eq!(remove(State(db.clone()), Path(1)).await.unwrap(), StatusCode::NO_CONTENT);
assert_eq!(remove(State(db.clone()), Path(1)).await.unwrap_err(), MISSING);
assert_eq!(find(State(db.clone()), Path(1)).await.unwrap_err(), MISSING);
assert_eq!(find(State(db), Path(2)).await.unwrap().0.title, "保留");"#,
    );
    step(
        8,
        "TaskFlow · 部署前健康检查",
        "实现 health，任务表可查询时返回 ok，空表也应通过。数据库不可用时返回 503 和 not ready。",
        "应用进程正常运行时，存储依赖仍可能失效。用于部署的就绪检查需要探测服务真正依赖的表。示例执行常量查询，练习增加任务表检查。避免在响应中泄露内部数据库错误。",
        "SELECT 1 FROM tasks LIMIT 1 配合 fetch_optional 即可区分空表和查询错误。",
        r#"let db = open("sqlite::memory:").await.unwrap();
let value: i64 = sqlx::query_scalar("SELECT 1").fetch_one(&db).await.unwrap();
println!("连接正常 {value}");"#,
        SETUP,
        r#"println!("{:?}", health(State(db)).await);"#,
        r#"assert_eq!(health(State(db.clone())).await.unwrap(), "ok");
sqlx::query("DROP TABLE tasks").execute(&db).await.unwrap();
assert_eq!(health(State(db)).await.unwrap_err(), (StatusCode::SERVICE_UNAVAILABLE, "not ready"));"#,
    );
    step(
        9,
        "TaskFlow · 组装路由与验收",
        "注册 GET /health，GET 和 POST /tasks，以及 GET、PUT、DELETE /tasks/{id}，注入同一个 SQLite 池。",
        "使用 Router 把前面实现的处理器组装起来。示例向单个路由发送内存请求，练习中需要让多个请求看到相同数据。验收模拟创建、读取、更新、删除和再次查询，请从首个失败的响应定位问题。",
        "注册 get(list).post(create) 和 get(find).put(replace).delete(remove)，最后调用 with_state(db)。",
        r#"let db = open("sqlite::memory:").await.unwrap();
let app = Router::new().route("/ready", get(health)).with_state(db);
println!("{:?}", client::send(app, "GET", "/ready", "").await);"#,
        SEED,
        r#"println!("{:?}", client::send(router(db), "GET", "/tasks", "").await);"#,
        r#"use client::send;
let app = router(db);
assert_eq!(send(app.clone(), "GET", "/health", "").await.1, "ok");
assert_eq!(send(app.clone(), "POST", "/tasks", "{\"title\":\"API\"}").await.0, StatusCode::CREATED);
let (code, body) = send(app.clone(), "GET", "/tasks", "").await;
assert_eq!(code, StatusCode::OK);
assert_eq!(serde_json::from_str::<Vec<Task>>(&body).unwrap().len(), 2);
let edit = "{\"title\":\"复盘\",\"done\":true}";
assert_eq!(send(app.clone(), "PUT", "/tasks/1", edit).await.0, StatusCode::OK);
let (_, body) = send(app.clone(), "GET", "/tasks/1", "").await;
assert!(serde_json::from_str::<Task>(&body).unwrap().done);
assert_eq!(send(app.clone(), "DELETE", "/tasks/1", "").await.0, StatusCode::NO_CONTENT);
assert_eq!(send(app, "GET", "/tasks/1", "").await.0, StatusCode::NOT_FOUND);"#,
    );
    step(
        10,
        "毕业项目 · 启动和部署 TaskFlow",
        "完成 endpoint，默认监听 127.0.0.1:3030，指定地址时解析并保留错误。再实现 select_user，alice 映射为 Some(0)，bob 映射为 Some(1)，其他或缺失身份返回 None。",
        "添加运行参数 --serve 启动服务。X-Demo-User 是本机可切换的模拟身份，不提供真实认证。src/accounts.rs 按身份选择独立数据库，再按标题、状态筛选和分页。对比两人的 /stats 并验证不能互相修改任务。默认运行只做自检，服务模式读取 TASKFLOW_ADDR 和 TASKFLOW_DATA_DIR。按 README 练习持久化、Ctrl+C 退出、Docker Compose 部署与重启。",
        "用 unwrap_or 和 parse 处理地址。用 match 精确匹配两个名字。src/access.rs 用两个身份验证任务隔离、搜索、分页和统计。",
        r#"let app = router(open("sqlite::memory:").await.unwrap());
println!("{:?}", client::send(app, "GET", "/health", "").await);"#,
        "",
        "",
        r#"assert_eq!(endpoint(None).unwrap().to_string(), "127.0.0.1:3030");
assert_eq!(endpoint(Some("127.0.0.1:8888")).unwrap().port(), 8888);
assert!(endpoint(Some("no-port")).is_err());
assert_eq!(select_user(Some("alice")), Some(0));
assert_eq!(select_user(Some("bob")), Some(1));
assert_eq!(select_user(Some("other")), None);
assert_eq!(select_user(None), None);
let db = open("sqlite::memory:").await.unwrap();
let (status, text) = client::send(router(db), "GET", "/health", "").await;
assert_eq!((status, text), (StatusCode::OK, "ok".into()));"#,
    );
    assert!(sections.next().is_none(), "unexpected TaskFlow exercise");
}
