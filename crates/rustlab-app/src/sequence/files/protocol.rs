// Compiled into the observer and the client. Never deserialize the learner's
// stdout as a result, even when it happens to be valid JSON.
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{self, Read};
use std::path::Path;

pub const INPUT: &str = "rustlab-sequence.in";
pub const OUTPUT: &str = "rustlab-sequence.out";
pub const MAX_RECORDS: usize = 1024 * 1024;
pub const MAX_FILE: usize = 16 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Scenario {
    ReadWrite,
    Corrupt,
}

impl Scenario {
    pub fn initial(self) -> Snapshot {
        match self {
            Self::ReadWrite => Snapshot::Missing,
            Self::Corrupt => Snapshot::Bytes("{坏文件".as_bytes().to_vec()),
        }
    }
}

/// Ok contains the learner's actual list, Err the io::ErrorKind name.
pub type Returned = Result<Vec<(String, bool)>, String>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Snapshot {
    Missing,
    Bytes(Vec<u8>),
    Unreadable(String),
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub returned: Returned,
    pub before: Snapshot,
    pub after: Snapshot,
}

impl Observation {
    pub fn bounded(&self) -> bool {
        let bounded = |s: &Snapshot| match s {
            Snapshot::Missing => true,
            Snapshot::Bytes(bytes) => bytes.len() <= MAX_FILE,
            Snapshot::Unreadable(error) => error.len() <= 256,
        };
        let valid = match &self.returned {
            Ok(list) => {
                list.len() <= 256 && list.iter().map(|t| t.0.len()).sum::<usize>() <= MAX_FILE
            }
            Err(kind) => !kind.is_empty() && kind.len() <= 64,
        };
        valid && bounded(&self.before) && bounded(&self.after)
    }
}

fn is_link(info: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        info.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    {
        info.is_symlink()
    }
}

// The stable Windows MetadataExt API doesn't expose a link count. Inspect
// the already-open handle rather than looking up the path a second time.
#[cfg(windows)]
fn check_links(file: &fs::File) -> io::Result<()> {
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;

    const FILE_STANDARD_INFO: i32 = 1;
    #[derive(Default)]
    #[repr(C)]
    struct StandardInfo {
        allocation_size: i64,
        end_of_file: i64,
        links: u32,
        delete_pending: u8,
        directory: u8,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetFileInformationByHandleEx(
            file: *mut c_void,
            class: i32,
            info: *mut c_void,
            size: u32,
        ) -> i32;
    }
    let mut info = StandardInfo::default();
    // SAFETY: the borrowed handle stays open, and the writable repr(C)
    // buffer matches FILE_STANDARD_INFO for the duration of this call.
    let ok = unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FILE_STANDARD_INFO,
            (&raw mut info).cast(),
            size_of::<StandardInfo>() as u32,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    if info.links > 1 {
        return Err(io::Error::other("文件包含硬链接"));
    }
    Ok(())
}

/// Both the observer and the client read a single, known path inside a fresh
/// directory. Refuse replacements such as junctions, symlinks and devices.
pub fn read_regular(path: &Path, max: usize) -> io::Result<Snapshot> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("缺少自测目录"))?;
    let info = fs::symlink_metadata(parent)?;
    if !info.is_dir() || is_link(&info) {
        return Err(io::Error::other("自测目录发生变化"));
    }
    let info = match fs::symlink_metadata(path) {
        Ok(info) => info,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Snapshot::Missing),
        Err(e) => return Err(e),
    };
    if !info.is_file() || is_link(&info) {
        return Err(io::Error::other("只读取普通文件"));
    }
    let mut options = fs::File::options();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    let file = options.open(path)?;
    let opened = file.metadata()?;
    if !opened.is_file() || is_link(&opened) {
        return Err(io::Error::other("文件类型发生变化"));
    }
    #[cfg(windows)]
    check_links(&file)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if opened.nlink() != 1 || (info.dev(), info.ino()) != (opened.dev(), opened.ino()) {
            return Err(io::Error::other("文件被替换或包含硬链接"));
        }
    }
    let mut bytes = Vec::new();
    file.take(max as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > max {
        return Err(io::Error::other(format!("超出 {max} 字节读取上限")));
    }
    Ok(Snapshot::Bytes(bytes))
}
