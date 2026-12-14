use super::Worker;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

pub(super) const MAX_OUTPUT: usize = 1024 * 1024;
const POLL: Duration = Duration::from_millis(20);

type Line = io::Result<(bool, String)>;

fn pipe(reader: impl Read + Send + 'static, stdout: bool, tx: mpsc::SyncSender<Line>) {
    thread::spawn(move || {
        let mut reader = BufReader::new(reader);
        loop {
            // Bound allocations even for a program which never prints a newline.
            let mut bytes = Vec::new();
            let result = reader
                .by_ref()
                .take(MAX_OUTPUT as u64 + 1)
                .read_until(b'\n', &mut bytes);
            let line = match result {
                Ok(0) => break,
                Ok(n) if n > MAX_OUTPUT => {
                    Err(io::Error::other("单行输出超过 1 MiB，已停止执行。"))
                }
                Ok(_) => Ok((stdout, String::from_utf8_lossy(&bytes).into_owned())),
                Err(err) => Err(err),
            };
            if tx.send(line).is_err() {
                break;
            }
        }
    });
}

impl Worker {
    pub(super) fn execute(
        &self,
        mut command: Command,
        input: &str,
        timeout: Duration,
        mut on_line: impl FnMut(bool, &str) -> io::Result<()>,
    ) -> io::Result<ExitStatus> {
        if self.cancelled() {
            return Err(io::ErrorKind::Interrupted.into());
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let mut process = ChildGuard(
            command
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()?,
        );
        #[cfg(windows)]
        let mut job = Some(attach(&process.0)?);

        let (tx, rx) = mpsc::sync_channel(16);
        pipe(process.0.stdout.take().unwrap(), true, tx.clone());
        pipe(process.0.stderr.take().unwrap(), false, tx);
        let mut stdin = process.0.stdin.take().unwrap();
        if input.is_empty() {
            drop(stdin);
        } else {
            let bytes = input.as_bytes().to_vec();
            thread::spawn(move || {
                // The program is free to close stdin without reading all input.
                let _ = stdin.write_all(&bytes);
            });
        }
        let start = Instant::now();
        loop {
            if self.cancelled() {
                return Err(io::ErrorKind::Interrupted.into());
            }
            if start.elapsed() > timeout {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    format!("执行超过 {} 秒，已停止。", timeout.as_secs()),
                ));
            }
            let status = process.0.try_wait()?;
            // If the launcher exits, terminate any descendants keeping pipes
            // open, then drain all remaining buffered output before Finished.
            #[cfg(windows)]
            if status.is_some() {
                drop(job.take());
            }
            match rx.recv_timeout(POLL) {
                Ok(result) => {
                    let (stdout, text) = result?;
                    on_line(stdout, &text)?;
                }
                Err(mpsc::RecvTimeoutError::Timeout) => (),
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    if let Some(status) = status {
                        return Ok(status);
                    }
                    thread::sleep(POLL);
                }
            }
        }
    }
}

// Covers all early returns, including failed Job Object assignment.
struct ChildGuard(Child);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        if !matches!(self.0.try_wait(), Ok(Some(_))) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

#[cfg(windows)]
fn attach(child: &Child) -> io::Result<std::os::windows::io::OwnedHandle> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject,
    };

    // SAFETY: the unnamed job has no inherited handles. OwnedHandle takes
    // exclusive ownership of the non-null handle and closes it on every exit.
    let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
    if handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    let job = unsafe { OwnedHandle::from_raw_handle(handle) };
    let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    // SAFETY: job and child handles remain alive for both calls. The supplied
    // buffer has the exact type and size expected by the information class.
    unsafe {
        if SetInformationJobObject(
            job.as_raw_handle(),
            JobObjectExtendedLimitInformation,
            std::ptr::from_ref(&info).cast(),
            std::mem::size_of_val(&info) as u32,
        ) == 0
            || AssignProcessToJobObject(job.as_raw_handle(), child.as_raw_handle()) == 0
        {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(job)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn pipe_preserves_unicode_crlf_and_output_without_newline() {
        let (tx, rx) = mpsc::sync_channel(2);
        pipe(Cursor::new("正在读取\r\n任务一".as_bytes()), false, tx);
        let output = rx.into_iter().collect::<io::Result<Vec<_>>>().unwrap();
        assert_eq!(
            output,
            [
                (false, "正在读取\r\n".to_owned()),
                (false, "任务一".to_owned())
            ]
        );
    }

    #[test]
    fn rejects_unbounded_output_without_waiting_for_newline() {
        let (tx, rx) = mpsc::sync_channel(1);
        pipe(io::repeat(b'x'), true, tx);
        assert!(rx.recv_timeout(Duration::from_secs(3)).unwrap().is_err());
    }
}
