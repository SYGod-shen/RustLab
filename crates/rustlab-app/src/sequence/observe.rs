// Compiled only in the temporary 04-10 project. Use File directly so a stop
// or unwind cannot erase the completed prefix. stdout stays the learner's.
#[test]
fn observe() -> std::io::Result<()> {
    use std::io::Write;
    use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
    use super::Command;
    let mut input = std::fs::File::open(wire::INPUT)?;
    let mut list = wire::items(&mut input)?;
    let mut output = std::fs::File::create_new(wire::OUTPUT)?;
    let mut size = 0;
    for _ in 0..wire::number(&mut input)? {
        let op = match wire::byte(&mut input)? {
            b'A' => Command::Add(wire::text(&mut input)?),
            b'F' => Command::Finish(wire::number(&mut input)?),
            b'D' => Command::Delete(wire::number(&mut input)?),
            _ => return Err(std::io::Error::other("无效操作")),
        };
        let returned = match catch_unwind(AssertUnwindSafe(|| super::apply(&mut list, op))) {
            Ok(value) => value,
            Err(error) => {
                output.write_all(b"!")?;
                resume_unwind(error);
            }
        };
        let mut record = vec![b'='];
        wire::put(&mut record, returned)?;
        wire::put_items(&mut record, &list)?;
        record.push(b';');
        size += record.len();
        if size >= wire::MAX_BYTES {
            return Err(std::io::Error::other("自测记录超过 1 MiB"));
        }
        output.write_all(&record)?;
    }
    output.write_all(b".")
}
