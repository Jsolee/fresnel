//! What differs between macOS, Windows and Linux: folders, fonts, the browser, opening files and
//! launching the editor on its own.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

/// A child process (ffmpeg, Chrome…) that does not open a console window from the Windows editor.
pub fn cmd(program: impl AsRef<OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

pub fn home() -> PathBuf {
    let v = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(v).map(PathBuf::from).unwrap_or_else(std::env::temp_dir)
}

/// ~/Movies on a Mac, the Videos folder elsewhere.
pub fn videos() -> PathBuf {
    home().join(if cfg!(target_os = "macos") { "Movies" } else { "Videos" })
}

fn first(candidates: &[PathBuf]) -> Option<PathBuf> {
    candidates.iter().find(|p| p.exists()).cloned()
}

fn env_dir(var: &str, rest: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(var).unwrap_or_default()).join(rest)
}

/// The system UI font for titles: SF Pro on a Mac, Segoe UI Variable (or Segoe UI) on Windows.
pub fn ui_font() -> PathBuf {
    let c: Vec<PathBuf> = if cfg!(target_os = "macos") {
        vec!["/System/Library/Fonts/SFNS.ttf".into()]
    } else if cfg!(windows) {
        vec![env_dir("WINDIR", "Fonts/SegUIVar.ttf"), env_dir("WINDIR", "Fonts/segoeui.ttf")]
    } else {
        ["/usr/share/fonts/truetype/inter/Inter-Variable.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", "/usr/share/fonts/TTF/DejaVuSans.ttf"].map(PathBuf::from).to_vec()
    };
    first(&c).unwrap_or_else(|| c[0].clone())
}

/// The editor's monospace font, when there is a good one.
pub fn mono_font() -> Option<PathBuf> {
    let mut c = vec![home().join("Library/Fonts/IBMPlexMono-Regular.ttf"), env_dir("LOCALAPPDATA", "Microsoft/Windows/Fonts/IBMPlexMono-Regular.ttf")];
    if cfg!(windows) {
        c.push(env_dir("WINDIR", "Fonts/CascadiaMono.ttf"));
        c.push(env_dir("WINDIR", "Fonts/consola.ttf"));
    }
    first(&c)
}

/// Google Chrome, or Microsoft Edge on Windows (same engine, always installed). FRESNEL_CHROME overrides.
pub fn chrome() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("FRESNEL_CHROME") {
        return Some(p.into());
    }
    let c: Vec<PathBuf> = if cfg!(target_os = "macos") {
        vec!["/Applications/Google Chrome.app/Contents/MacOS/Google Chrome".into(), home().join("Applications/Google Chrome.app/Contents/MacOS/Google Chrome")]
    } else if cfg!(windows) {
        let mut v = vec![];
        for base in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
            v.push(env_dir(base, "Google/Chrome/Application/chrome.exe"));
        }
        for base in ["ProgramFiles(x86)", "ProgramFiles"] {
            v.push(env_dir(base, "Microsoft/Edge/Application/msedge.exe"));
        }
        v
    } else {
        ["/usr/bin/google-chrome", "/usr/bin/google-chrome-stable", "/usr/bin/chromium", "/usr/bin/chromium-browser"].map(PathBuf::from).to_vec()
    };
    first(&c)
}

/// Open a file with its default app.
pub fn open(path: &Path) {
    let _ = if cfg!(target_os = "macos") {
        Command::new("open").arg(path).status()
    } else if cfg!(windows) {
        Command::new("explorer").arg(path).status()
    } else {
        Command::new("xdg-open").arg(path).status()
    };
}

/// Show a file in Finder or Explorer.
pub fn reveal(path: &Path) {
    let _ = if cfg!(target_os = "macos") {
        Command::new("open").arg("-R").arg(path).status()
    } else if cfg!(windows) {
        Command::new("explorer").arg(format!("/select,{}", path.display())).status()
    } else {
        Command::new("xdg-open").arg(path.parent().unwrap_or(path)).status()
    };
}

/// Whether a process is still running.
pub fn alive(pid: u32) -> bool {
    #[cfg(unix)]
    {
        unsafe { libc::kill(pid as i32, 0) == 0 }
    }
    #[cfg(windows)]
    {
        cmd("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH", "/FO", "CSV"])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).contains(&format!("\"{pid}\"")))
            .unwrap_or(false)
    }
}

/// Start a program that outlives this one (the editor launched from the MCP server).
pub fn spawn_detached(mut cmd: Command) -> std::io::Result<()> {
    use std::process::Stdio;
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(unix)]
    unsafe {
        use std::os::unix::process::CommandExt;
        cmd.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }
    cmd.spawn().map(|_| ())
}

/// On Windows Fresnel is a console program, so the CLI and the MCP server behave in a terminal. When
/// the editor is opened from Explorer or the Start menu the console is its own: close it.
pub fn hide_own_console() {
    #[cfg(windows)]
    {
        unsafe extern "system" {
            fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
            fn FreeConsole() -> i32;
        }
        let mut ids = [0u32; 4];
        unsafe {
            if GetConsoleProcessList(ids.as_mut_ptr(), 4) == 1 {
                FreeConsole();
            }
        }
    }
}
