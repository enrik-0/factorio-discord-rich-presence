//! Copying text to the clipboard on Linux.
//!
//! There's no clipboard API without a toolkit, so this hands the text to
//! whichever of the usual command-line tools is installed: `wl-copy` on
//! Wayland, `xclip` or `xsel` on X11. If none exists the caller falls back to
//! printing the line, which is always shown anyway.

use std::io::Write;
use std::process::{Command, Stdio};

use anyhow::{bail, Context, Result};

type Tool = (&'static str, &'static [&'static str]);

/// A tool and the arguments that make it read the clipboard text from stdin.
const TOOLS: &[Tool] = &[
    ("wl-copy", &[]),
    ("xclip", &["-selection", "clipboard"]),
    ("xsel", &["--clipboard", "--input"]),
];

/// Tools to try, in order: the one that matches the session first.
fn order(wayland: bool) -> Vec<&'static Tool> {
    let mut tools: Vec<_> = TOOLS.iter().collect();
    if !wayland {
        tools.sort_by_key(|(name, _)| *name == "wl-copy");
    }
    tools
}

pub fn copy(text: &str) -> Result<()> {
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
    for (name, args) in order(wayland) {
        match try_tool(name, args, text) {
            Ok(()) => return Ok(()),
            // Not installed: try the next one. Anything else is worth reporting.
            Err(err) if is_missing(&err) => continue,
            Err(err) => return Err(err),
        }
    }
    bail!("no clipboard tool found (install wl-clipboard, xclip or xsel)")
}

fn is_missing(err: &anyhow::Error) -> bool {
    err.downcast_ref::<std::io::Error>()
        .is_some_and(|io| io.kind() == std::io::ErrorKind::NotFound)
}

fn try_tool(name: &str, args: &[&str], text: &str) -> Result<()> {
    let mut child = Command::new(name)
        .args(args)
        .stdin(Stdio::piped())
        // These tools stay in the background serving the clipboard: they must
        // not keep our output pipes open.
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(anyhow::Error::from)?;

    child
        .stdin
        .take()
        .context("could not open the clipboard tool's input")?
        .write_all(text.as_bytes())
        .with_context(|| format!("could not send the text to {name}"))?;

    let status = child.wait()?;
    if !status.success() {
        bail!("{name} failed ({status})");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(wayland: bool) -> Vec<&'static str> {
        order(wayland).into_iter().map(|(name, _)| *name).collect()
    }

    #[test]
    fn wayland_tries_wl_copy_first() {
        assert_eq!(names(true)[0], "wl-copy");
    }

    #[test]
    fn x11_tries_wl_copy_last() {
        assert_eq!(names(false), ["xclip", "xsel", "wl-copy"]);
    }

    #[test]
    fn a_missing_tool_is_recognised() {
        let err = try_tool("definitely-not-a-real-clipboard-tool", &[], "x").unwrap_err();
        assert!(is_missing(&err));
    }
}
