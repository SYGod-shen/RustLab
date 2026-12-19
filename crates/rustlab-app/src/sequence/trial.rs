// 04-10 试用草稿 · 先运行两组自测，再试着修复它们。
enum Command { Add(String), Finish(usize), Delete(usize) }

fn apply(v: &mut Vec<(String, bool)>, cmd: Command) -> usize {
    match cmd {
        Command::Add(title) => v.push((title, false)),
        Command::Finish(i) => {
            if let Some(t) = v.get_mut(i) { t.1 = !t.1; }
        }
        Command::Delete(i) => {
            if i < v.len() { v.swap_remove(i); }
        }
    }
    v.len()
}

fn main() {
    let mut tasks = Vec::new();
    apply(&mut tasks, Command::Add("周报".into()));
    apply(&mut tasks, Command::Finish(0));
    println!("{tasks:?}");
}
