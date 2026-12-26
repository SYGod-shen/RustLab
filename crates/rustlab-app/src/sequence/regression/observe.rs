// Compiled only in a disposable 04-10 project. A separate file for each test
// distinguishes a failed assertion, an apply panic and an interrupted process.
use super::Command;
use ::std::io::Write as _;
use ::std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

fn items(rows: &[(&str, bool)]) -> Vec<(String, bool)> {
    rows.iter().map(|&(s, b)| (s.to_owned(), b)).collect()
}

struct Record {
    file: ::std::fs::File,
    bytes: usize,
}

impl Record {
    fn new(path: &str) -> Self {
        Self {
            file: ::std::fs::File::create_new(path).unwrap(),
            bytes: 0,
        }
    }

    fn apply(&mut self, v: &mut Vec<(String, bool)>, op: Command) -> usize {
        let len = match catch_unwind(AssertUnwindSafe(|| super::apply(v, op))) {
            Ok(n) => n,
            Err(panic) => {
                self.file.write_all(b"!").unwrap();
                resume_unwind(panic);
            }
        };
        let mut row = vec![b'='];
        wire::put(&mut row, len).unwrap();
        wire::put_items(&mut row, v).unwrap();
        row.push(b';');
        self.bytes += row.len();
        ::std::assert!(self.bytes < wire::MAX_BYTES, "单条回归测试记录超过 1 MiB");
        self.file.write_all(&row).unwrap();
        len
    }

    fn check(&mut self, assertions: impl FnOnce()) {
        if let Err(panic) = catch_unwind(AssertUnwindSafe(assertions)) {
            self.file.write_all(b"x").unwrap();
            resume_unwind(panic);
        }
    }

    fn finish(mut self) {
        self.file.write_all(b".").unwrap();
    }
}
