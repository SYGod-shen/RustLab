use super::Worker;
use std::env;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

pub(super) enum Toolchain {
    Mise(PathBuf),
    Native(PathBuf),
}

fn exe(name: &str) -> String {
    format!("{name}{}", env::consts::EXE_SUFFIX)
}

fn paths() -> Vec<PathBuf> {
    env::split_paths(&env::var_os("PATH").unwrap_or_default())
        .filter(|dir| dir.is_absolute())
        .collect()
}

impl Toolchain {
    fn candidates() -> Vec<Self> {
        let mut search = paths();
        let home =
            env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
        if let Some(home) = &home {
            search.push(home.join(".local/bin"));
        }
        #[cfg(windows)]
        if let Some(local) = env::var_os("LOCALAPPDATA") {
            search.push(PathBuf::from(local).join("Microsoft/WinGet/Links"));
        }
        let mut candidates = Vec::new();
        if let Some(mise) = search
            .iter()
            .map(|dir| dir.join(exe("mise")))
            .find(|p| p.is_file())
        {
            candidates.push(Self::Mise(mise));
        }
        if let Some(cargo) = env::var_os("CARGO_HOME") {
            search.push(PathBuf::from(cargo).join("bin"));
        }
        if let Some(home) = &home {
            search.push(home.join(".cargo/bin"));
        }
        // Do not retry a broken mise shim as the "standalone" fallback.
        for dir in search {
            if dir.is_absolute()
                && !dir.ends_with("mise/shims")
                && dir.join(exe("cargo")).is_file()
                && dir.join(exe("rustc")).is_file()
                && !candidates
                    .iter()
                    .any(|c| matches!(c, Self::Native(other) if *other == dir))
            {
                candidates.push(Self::Native(dir));
            }
        }
        candidates
    }

    pub(super) fn command(&self, tool: &str, cwd: &Path) -> Command {
        let mut cmd = match self {
            Self::Mise(path) => {
                let mut cmd = Command::new(path);
                cmd.args(["exec", "--", tool]);
                cmd
            }
            Self::Native(dir) => {
                let mut cmd = Command::new(dir.join(exe(tool)));
                // Keep Cargo and the rustc/rustfmt that it invokes on the same toolchain.
                if let Ok(path) = env::join_paths(std::iter::once(dir.clone()).chain(paths())) {
                    cmd.env("PATH", path);
                }
                cmd
            }
        };
        cmd.current_dir(cwd)
            .env("MISE_AUTO_INSTALL", "false")
            .env("MISE_OFFLINE", "true")
            .env("RUSTUP_AUTO_INSTALL", "0")
            .env("CARGO_TERM_COLOR", "never");
        cmd
    }
}

impl Worker {
    fn version(&self, toolchain: &Toolchain, name: &str) -> io::Result<String> {
        let mut cmd = toolchain.command(name, &self.request.cwd);
        cmd.arg("--version");
        let mut output = String::new();
        let mut error = String::new();
        let status = self.execute(cmd, "", Duration::from_secs(8), |stdout, line| {
            let text = if stdout { &mut output } else { &mut error };
            if text.len() < 4096 {
                text.push_str(line);
            }
            Ok(())
        })?;
        let version = output.trim();
        if status.success() && version.starts_with(name.strip_suffix("-driver").unwrap_or(name)) {
            Ok(version.to_owned())
        } else {
            Err(io::Error::other(format!(
                "{name} 版本检查失败：{}",
                error.lines().last().unwrap_or("工具不可用")
            )))
        }
    }

    pub(super) fn detect(&self) -> io::Result<Toolchain> {
        for tools in Toolchain::candidates() {
            let result = self
                .version(&tools, "cargo")
                .and_then(|cargo| self.version(&tools, "rustc").map(|rustc| (cargo, rustc)));
            let name = match tools {
                Toolchain::Mise(_) => "mise",
                Toolchain::Native(_) => "本机 Rust",
            };
            match result {
                Ok((cargo, rustc)) => {
                    self.output(format!("{name} · {rustc} · {cargo}\n"));
                    return Ok(tools);
                }
                Err(e) if !self.cancelled() => self.output(format!("{name} 不可用：{e}\n")),
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::other(
            "未找到可用的 Cargo 和 rustc。请检查 mise 的 Rust 配置，或安装本机 Rust 后重启应用。",
        ))
    }

    pub(super) fn probe(&self, tools: &Toolchain) -> io::Result<bool> {
        for tool in ["rustfmt", "clippy-driver", "rust-analyzer"] {
            match self.version(tools, tool) {
                Ok(version) => self.output(format!("✓ {version}\n")),
                Err(e) if self.cancelled() => return Err(e),
                Err(_) => self.output(format!("○ {tool} 未就绪，相关辅助功能暂不可用。\n")),
            }
        }
        let mut sysroot = tools.command("rustc", &self.request.cwd);
        sysroot.args(["--print", "sysroot"]);
        let mut sources = false;
        self.execute(sysroot, "", Duration::from_secs(8), |stdout, line| {
            if stdout {
                sources = Path::new(line.trim())
                    .join("lib/rustlib/src/rust/library")
                    .is_dir();
            }
            Ok(())
        })?;
        self.output(if sources {
            "✓ rust-src\n"
        } else {
            "○ rust-src 未就绪，标准库源码导航可能受限。\n"
        });

        // Compile an isolated, built-in sample, never the learner's code here.
        self.output("正在检查 Rust 2024 编译与链接环境…\n");
        let temp = tempfile::tempdir()?;
        let mut cmd = tools.command("rustc", &self.request.cwd);
        cmd.args(["--edition=2024", "--crate-name", "rustlab_probe", "-o"])
            .arg(temp.path().join(exe("probe")))
            .arg("-");
        let status = self.execute(cmd, "fn main() {}\n", Duration::from_secs(45), |_, line| {
            self.output(line);
            Ok(())
        })?;
        self.output(if status.success() {
            "✓ 编译及链接通过，可以开始练习。\n"
        } else {
            "编译或链接失败。Windows MSVC 用户请检查 C++ 生成工具与 Windows SDK。\n"
        });
        Ok(status.success())
    }
}
