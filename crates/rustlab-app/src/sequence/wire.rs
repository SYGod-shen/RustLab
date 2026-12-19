// Shared by the app and the std-only observer compiled in the temporary project.
// Strings are length-prefixed UTF-8. They never appear in Rust source or argv.
use std::io::{self, Read, Write};

pub(super) const INPUT: &str = "rustlab-sequence.in";
pub(super) const OUTPUT: &str = "rustlab-sequence.out";
pub(super) const MAX_BYTES: usize = 1024 * 1024;

pub(super) fn put(w: &mut impl Write, n: usize) -> io::Result<()> {
    w.write_all(&(n as u64).to_le_bytes())
}

pub(super) fn number(r: &mut impl Read) -> io::Result<usize> {
    let mut b = [0; 8];
    r.read_exact(&mut b)?;
    usize::try_from(u64::from_le_bytes(b)).map_err(io::Error::other)
}

pub(super) fn byte(r: &mut impl Read) -> io::Result<u8> {
    let mut b = [0];
    r.read_exact(&mut b)?;
    Ok(b[0])
}

pub(super) fn put_text(w: &mut impl Write, s: &str) -> io::Result<()> {
    if s.len() > 8192 {
        return Err(io::Error::other("单个任务标题超过 8192 字节"));
    }
    put(w, s.len())?;
    w.write_all(s.as_bytes())
}

pub(super) fn text(r: &mut impl Read) -> io::Result<String> {
    let n = number(r)?;
    if n > 8192 {
        return Err(io::Error::other("无效标题长度"));
    }
    let mut bytes = vec![0; n];
    r.read_exact(&mut bytes)?;
    String::from_utf8(bytes).map_err(io::Error::other)
}

pub(super) fn put_items(w: &mut impl Write, items: &[(String, bool)]) -> io::Result<()> {
    if items.len() > 256 {
        return Err(io::Error::other("单步清单超过 256 项"));
    }
    put(w, items.len())?;
    for (s, done) in items {
        put_text(w, s)?;
        w.write_all(&[u8::from(*done)])?;
    }
    Ok(())
}

pub(super) fn items(r: &mut impl Read) -> io::Result<Vec<(String, bool)>> {
    let n = number(r)?;
    if n > 256 {
        return Err(io::Error::other("无效清单长度"));
    }
    let mut items = Vec::with_capacity(n);
    for _ in 0..n {
        let title = text(r)?;
        let done = match byte(r)? {
            0 => false,
            1 => true,
            _ => return Err(io::Error::other("无效完成状态")),
        };
        items.push((title, done));
    }
    Ok(items)
}
