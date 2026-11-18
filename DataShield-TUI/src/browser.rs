//! The user's browser: which one is the default, and how a URL is handed to it.
//!
//! Two jobs, both best-effort and both portable across Linux, macOS and
//! Windows:
//!
//!   * [`open_url`] — hand a URL (or a file) to the desktop's opener, detached,
//!     with its output thrown away. A TUI must never block on a browser
//!     starting up, and a chatty opener must never scribble over the frame.
//!   * [`default_browser`] — which browser the desktop would open it in, and
//!     which FAMILY it belongs to. The family is what decides which extension
//!     store the "install extension" settings row points at: the Chromium
//!     family shares the Chrome Web Store, the Gecko family shares Mozilla's
//!     add-ons site.
//!
//! The detection is three small parsers over what each platform stores
//! (an XDG `.desktop` name, a LaunchServices plist, a registry ProgId) — pure
//! functions, unit-tested with fixtures, never with the machine the suite runs
//! on. A platform that answers nothing is [`BrowserFamily::Unknown`]; nothing
//! here ever panics or blocks on a tool that is missing.

use std::process::Command;

pub use datashield_core::browser::*;

/// Hands `target` (a URL or a path) to the desktop's opener, DETACHED: no
/// waiting, no output on the frame, and the child is reaped by a thread of its
/// own (a `Child` has no reaping `Drop`, so without it every open would leave a
/// zombie until the app quits). `Err` = no opener could be spawned at all (a
/// bare TTY, no desktop session); the caller toasts.
pub fn open_url(target: &str) -> std::io::Result<()> {
    let mut cmd = opener_command(target);
    let mut child = cmd
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// The platform's opener, with `target` as its argument.
fn opener_command(target: &str) -> Command {
    #[cfg(target_os = "macos")]
    {
        let mut c = Command::new("open");
        c.arg(target);
        return c;
    }
    #[cfg(target_os = "windows")]
    {
        // `rundll32 url.dll,FileProtocolHandler` takes the URL as one argument,
        // which `cmd /c start` would not (its quoting rules eat `&` and `#`).
        let mut c = Command::new("rundll32");
        c.arg("url.dll,FileProtocolHandler").arg(target);
        return c;
    }
    #[allow(unreachable_code)]
    {
        let mut c = Command::new("xdg-open");
        c.arg(target);
        c
    }
}

// ---- getting the user's attention ------------------------------------------

/// A desktop notification, best-effort and detached: `notify-send` on Linux,
/// `osascript` on macOS, nothing on Windows yet. A missing tool is not an
/// error — the status line said the same thing already.
pub fn notify(title: &str, body: &str) {
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _ = (title, body);
    }
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    notify_via_command(title, body);
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn notify_via_command(title: &str, body: &str) {
    let mut cmd = {
        #[cfg(target_os = "macos")]
        {
            let mut c = Command::new("osascript");
            c.arg("-e").arg(format!(
                "display notification \"{}\" with title \"{}\"",
                body.replace('"', "'"),
                title.replace('"', "'")
            ));
            c
        }
        #[cfg(target_os = "linux")]
        {
            let mut c = Command::new("notify-send");
            c.arg("--app-name=DataShield").arg(title).arg(body);
            c
        }
    };
    if let Ok(mut child) = cmd
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
    {
        std::thread::spawn(move || {
            let _ = child.wait();
        });
    }
}

/// Brings DataShield's own window forward, best-effort: inside the dedicated
/// kitty window (`dist/datashield`, remote control on) `kitty @ focus-window`
/// does it; on Hyprland the compositor can be asked by window class. Anywhere
/// else this quietly does nothing — the notification above still lands.
pub fn bring_to_front() {
    let spawn = |mut c: Command| {
        if let Ok(mut child) = c
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
        {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
    };
    if let Some(mut c) = crate::blur::remote_control() {
        c.arg("focus-window");
        spawn(c);
    }
    if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
        let mut c = Command::new("hyprctl");
        c.args(["dispatch", "focuswindow", "class:DataShield"]);
        spawn(c);
    }
}

