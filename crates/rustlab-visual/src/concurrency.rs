use crate::lesson::{Frame, Lesson};

pub(super) const THREADS: Lesson = Lesson {
    title: "多线程",
    course: (8, 5),
    question: "主线程能在工作线程结束前计算另一半吗？",
    lines: &[
        "let a = [1, 2, 3, 4];",
        "std::thread::scope(|scope| {",
        "    let h = scope.spawn(|| {",
        "        a[0] + a[1]",
        "    });",
        "    let right = a[2] + a[3];",
        "    let left = h.join().unwrap();",
        r#"    println!("{}", left + right);"#,
        "});",
    ],
    tracks: ["主线程", "工作线程", "已汇总"],
    frames: &[
        Frame(
            1,
            ["准备", "未启动", "—"],
            "两个线程将共享读取数组。作用域保证工作线程不会比数组活得更久。",
        ),
        Frame(
            3,
            ["启动线程", "可运行", "—"],
            "以下展示一种可能的调度顺序。系统也可以先运行工作线程。",
        ),
        Frame(
            6,
            ["3 + 4", "可运行", "—"],
            "主线程先得到 7，不依赖另一半结果。",
        ),
        Frame(
            7,
            ["等待", "运行中", "—"],
            "此时调用 join，需要等到工作线程返回。如果它已经结束，就无需等待。",
        ),
        Frame(
            4,
            ["等待", "1 + 2", "—"],
            "工作线程只读前两个元素，返回 3。",
        ),
        Frame(7, ["取得 3", "结束", "—"], "join 返回 Ok(3)，主线程继续。"),
        Frame(
            8,
            ["求和", "结束", "10"],
            "调度顺序可能改变，汇总总是在 join 成功之后。",
        ),
    ],
    output: "10",
};

pub(super) const MUTEX: Lesson = Lesson {
    title: "Mutex",
    course: (8, 7),
    question: "持有锁时另一个线程能写入吗？谁负责释放锁？",
    lines: &[
        "use std::sync::{Mutex, TryLockError};",
        "let n = Mutex::new(0);",
        "let mut g = n.lock().unwrap();",
        "*g += 1;",
        "std::thread::scope(|s| {",
        "    s.spawn(|| {",
        "        let result = n.try_lock();",
        "        assert!(matches!(result, Err(TryLockError::WouldBlock)));",
        "    });",
        "});",
        "drop(g);",
        "let mut h = n.lock().unwrap();",
        "*h += 1;",
        r#"println!("{}", *h);"#,
        "drop(h);",
    ],
    tracks: ["持锁者", "工作线程", "计数"],
    frames: &[
        Frame(2, ["空闲", "未启动", "0"], "Mutex 保护一个计数器。"),
        Frame(
            3,
            ["主线程 g", "未启动", "0"],
            "lock 成功返回守卫 g，只有持有者可以修改计数。",
        ),
        Frame(
            4,
            ["主线程 g", "未启动", "1"],
            "通过 g 写入 1，写入完成并不会自动解锁。",
        ),
        Frame(
            7,
            ["主线程 g", "竞争失败", "1"],
            "try_lock 立即返回 WouldBlock。这里若阻塞等待，主线程又在等作用域结束，就会死锁。",
        ),
        Frame(
            11,
            ["空闲", "结束", "1"],
            "作用域已等到工作线程退出。主线程显式丢弃 g，锁才释放。",
        ),
        Frame(
            12,
            ["主线程 h", "结束", "1"],
            "再次加锁成功，新守卫 h 可以访问已有的 1。",
        ),
        Frame(
            13,
            ["主线程 h", "结束", "2"],
            "通过 h 增加计数，随后打印 2。",
        ),
        Frame(
            15,
            ["空闲", "结束", "2"],
            "丢弃 h 后锁再次可用。守卫离开作用域也会释放锁。",
        ),
    ],
    output: "2",
};

pub(super) const FUTURE: Lesson = Lesson {
    title: "Future",
    course: (9, 1),
    question: "任务返回 Pending 后，谁通知执行器再次轮询？",
    lines: &[
        "use std::{sync::{Arc, mpsc}, task::*};",
        "struct Task(mpsc::Sender<()>);",
        "impl Wake for Task {",
        "    fn wake(self: Arc<Self>) { self.0.send(()).unwrap(); }",
        "}",
        "let (tx, queue) = mpsc::channel();",
        "let w = Waker::from(Arc::new(Task(tx)));",
        "let cx = &mut Context::from_waker(&w);",
        "let mut saved = None;",
        "let f = std::future::poll_fn(|cx| {",
        "    if saved.is_some() { return Poll::Ready(42); }",
        "    saved = Some(cx.waker().clone());",
        "    Poll::Pending",
        "});",
        "let mut f = std::pin::pin!(f);",
        "assert_eq!(f.as_mut().poll(cx), Poll::Pending);",
        "w.wake_by_ref();",
        "queue.try_recv().unwrap();",
        r#"println!("{:?}", f.as_mut().poll(cx));"#,
    ],
    tracks: ["执行器", "Future", "就绪队列"],
    frames: &[
        Frame(
            6,
            ["建队列", "未创建", "空"],
            "这里用通道作单任务队列，一条空消息代表该任务可以再试一次。",
        ),
        Frame(
            10,
            ["准备", "未轮询", "空"],
            "创建 Future 不会运行闭包。pin 固定它，便于通过可变引用轮询。",
        ),
        Frame(
            16,
            ["首次 poll", "执行中", "空"],
            "第一次轮询把带有唤醒器的上下文交给 Future。",
        ),
        Frame(
            12,
            ["轮询中", "保存 waker", "空"],
            "保存唤醒器。本例用是否已保存来区分首次和再次轮询。",
        ),
        Frame(
            13,
            ["收回控制", "Pending", "空"],
            "暂时没有结果，执行器可以去做别的事。",
        ),
        Frame(
            17,
            ["收到通知", "待轮询", "1 条"],
            "用同一个唤醒器模拟外部事件。wake 只发送通知，不直接计算结果。",
        ),
        Frame(
            18,
            ["取出任务", "待轮询", "空"],
            "执行器从队列收到消息，决定再次 poll。一般情况下唤醒并不保证已经就绪。",
        ),
        Frame(
            19,
            ["再次 poll", "Ready(42)", "空"],
            "闭包这次返回 Ready(42)。任务完成，不再轮询。",
        ),
    ],
    output: "Ready(42)",
};
