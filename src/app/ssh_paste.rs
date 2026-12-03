//! SSH-Image-Paste hint glue.
//!
//! Image paste in the Claude pane (`Ctrl+V`) cannot transparently reach the
//! upstream Mac/Windows pasteboard over an SSH PTY — the byte `0x16` flows
//! to the Claude CLI on the remote host, which then tries to read its own
//! local clipboard and finds nothing. This module surfaces a one-time
//! footer hint pointing the user at `cc-clip`
//! (https://github.com/ShunmeiCho/cc-clip) and persists the dismissed flag
//! so we do not nag on every keypress.
//!
//! The keystroke itself is *not* consumed — callers still pass `0x16` to
//! the PTY so the Claude CLI keeps its existing behavior (no regression
//! for users who later configure `cc-clip` and have the Claude side
//! cooperate).

use super::App;

impl App {
    /// Trigger the one-shot SSH image paste hint and persist the dismissed
    /// flag so the user is not reminded again.
    ///
    /// Called from the keyboard handler when all of these are true:
    /// - active pane is `PaneId::Claude`
    /// - keystroke is `Ctrl+V` (not `Cmd+V`)
    /// - `clipboard::is_ssh_session()` reports true
    /// - `config.ssh.enabled` and not yet `notification_dismissed`
    pub(super) fn show_ssh_image_paste_hint(&mut self) {
        self.ssh_image_paste_hint = Some((
            "Image paste over SSH: paste the image Base64-encoded (iTerm2 offers it) — see Settings → SSH."
                .to_string(),
            std::time::Instant::now(),
        ));
        self.config.ssh.notification_dismissed = true;
        // Best-effort persist — if the save fails (read-only FS, perms),
        // the hint will fire again next session, which is acceptable.
        let _ = crate::config::save_config(&self.config);
    }

    /// A paste that is a Base64-encoded image (see `crate::image_paste`) is
    /// written to a file on this host; the returned text — the path plus a
    /// trailing space — is what the terminal pane receives instead of the
    /// Base64 block. `None` means "not an image, paste the text as it is".
    ///
    /// This is the route that works over SSH without any helper: the image
    /// travels as text through the PTY and becomes a file where the agent
    /// can read it.
    pub(super) fn pasted_image_path(&mut self, text: &str) -> Option<String> {
        // No terminal behind the pane (startup dialog still open): nothing
        // could receive the path, so do not leave an orphaned file behind.
        if !self.terminals.contains_key(&self.active_pane) {
            return None;
        }
        let image = crate::image_paste::decode_image_paste(text)?;
        let saved = crate::image_paste::save(&image).and_then(|path| {
            crate::image_paste::path_for_paste(&path)
                .map(|text| (path, text))
                .ok_or_else(|| std::io::Error::other("cache path cannot be typed"))
        });
        match saved {
            Ok((path, text)) => {
                self.ssh_image_paste_hint = Some((
                    format!(
                        "Image saved ({} KB) — path pasted: {}",
                        image.bytes.len().div_ceil(1024),
                        path.display()
                    ),
                    std::time::Instant::now(),
                ));
                Some(format!("{text} "))
            }
            Err(e) => {
                // Pasting several hundred kilobytes of Base64 into the agent
                // helps nobody; drop the block and say why.
                self.ssh_image_paste_hint = Some((
                    format!("Pasted image could not be saved: {e}"),
                    std::time::Instant::now(),
                ));
                Some(String::new())
            }
        }
    }
}
