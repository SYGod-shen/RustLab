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
