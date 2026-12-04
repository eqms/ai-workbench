use anyhow::Result;
use portable_pty::{CommandBuilder, NativePtySystem, PtySize, PtySystem};
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;

/// Lock a mutex, recovering from poisoning.
/// If another thread panicked while holding the lock, we still get access
/// to the data rather than propagating the panic.
fn lock_or_recover<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Callbacks for handling terminal queries (DSR, DA) that require responses
/// back to the child process running inside the PTY.
pub struct PtyCallbacks {
    pending_responses: Vec<Vec<u8>>,
    /// Host capability reply for program status (OSC 7501). `Some` only for
    /// the AI pane, and only when the host terminal supports the protocol.
    status_relay: Option<String>,
    /// Program status reports waiting for the UI thread to write them to
    /// the host terminal.
    pending_host_reports: Vec<Vec<u8>>,
}

impl PtyCallbacks {
    fn new(status_relay: Option<String>) -> Self {
        Self {
            pending_responses: Vec::new(),
            status_relay,
            pending_host_reports: Vec::new(),
        }
    }

    fn drain_responses(&mut self) -> Vec<Vec<u8>> {
        std::mem::take(&mut self.pending_responses)
    }
}

impl vt100::Callbacks for PtyCallbacks {
    fn unhandled_osc(&mut self, _screen: &mut vt100::Screen, params: &[&[u8]]) {
        let Some(host_reply) = self.status_relay.as_deref() else {
            return;
        };
        match crate::program_status::classify_osc(params) {
            Some(crate::program_status::OscAction::Query) => self
                .pending_responses
                .push(crate::program_status::osc_sequence(host_reply)),
            Some(crate::program_status::OscAction::Report(payload)) => self
                .pending_host_reports
                .push(crate::program_status::osc_sequence(&payload)),
            None => {}
        }
    }

    fn unhandled_csi(
        &mut self,
        screen: &mut vt100::Screen,
        i1: Option<u8>,
        _i2: Option<u8>,
        params: &[&[u16]],
        c: char,
    ) {
        let param = params.first().and_then(|p| p.first()).copied().unwrap_or(0);
        match (i1, c) {
            // DSR/CPR: \x1b[6n or \x1b[?6n → respond \x1b[{row+1};{col+1}R
            (None, 'n') | (Some(b'?'), 'n') if param == 6 => {
                let (row, col) = screen.cursor_position();
                self.pending_responses
                    .push(format!("\x1b[{};{}R", row + 1, col + 1).into_bytes());
            }
            // DA: \x1b[c / \x1b[0c → respond \x1b[?1;2c (VT100 with AVO)
            (None, 'c') if param == 0 => {
                self.pending_responses.push(b"\x1b[?1;2c".to_vec());
            }
            // DA2: \x1b[>c / \x1b[>0c → respond \x1b[>0;0;0c
            (Some(b'>'), 'c') if param == 0 => {
                self.pending_responses.push(b"\x1b[>0;0;0c".to_vec());
            }
            _ => {}
        }
    }
}

/// Direction of a mouse-wheel event forwarded to the PTY.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WheelDirection {
    Up,
    Down,
}

/// Phase of a left-button mouse interaction forwarded to the PTY.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButtonEvent {
    Press,
    /// Motion while the button is held down.
    Drag,
    Release,
}

/// Whether an application that requested `mode` wants to hear about `event`.
/// X10 (`Press`, DECSET 9) only ever reports presses; motion requires
/// 1002/1003. Sending a report the app never asked for would desynchronize
/// its own button-state tracking.
pub(crate) fn mode_reports(mode: vt100::MouseProtocolMode, event: MouseButtonEvent) -> bool {
    use vt100::MouseProtocolMode as Mode;
    match event {
        MouseButtonEvent::Press => mode != Mode::None,
        MouseButtonEvent::Release => {
            matches!(
                mode,
                Mode::PressRelease | Mode::ButtonMotion | Mode::AnyMotion
            )
        }
        MouseButtonEvent::Drag => matches!(mode, Mode::ButtonMotion | Mode::AnyMotion),
    }
}

/// Encode a left-button event in the requested xterm mouse protocol encoding.
/// SGR distinguishes press from release by the final byte (`M` vs `m`) and
/// keeps button 0; the legacy X10 encoding has no release button and reports
/// 3 instead. Motion sets the 32 bit in both encodings.
pub(crate) fn encode_mouse_button_event(
    event: MouseButtonEvent,
    encoding: vt100::MouseProtocolEncoding,
    col: u16,
    row: u16,
) -> Vec<u8> {
    match encoding {
        vt100::MouseProtocolEncoding::Sgr => {
            let btn: u8 = match event {
                MouseButtonEvent::Press | MouseButtonEvent::Release => 0,
                MouseButtonEvent::Drag => 32,
            };
            let final_byte = if event == MouseButtonEvent::Release {
                'm'
            } else {
                'M'
            };
            format!("\x1b[<{btn};{col};{row}{final_byte}").into_bytes()
        }
        _ => {
            let btn: u8 = match event {
                MouseButtonEvent::Press => 0,
                MouseButtonEvent::Release => 3,
                MouseButtonEvent::Drag => 32,
            };
            let cx = (32u16 + col).min(255) as u8;
            let cy = (32u16 + row).min(255) as u8;
            vec![0x1b, b'[', b'M', 32 + btn, cx, cy]
        }
    }
}

/// Encode a wheel event in the requested xterm mouse protocol encoding.
/// SGR: `ESC [ < btn ; col ; row M`. Otherwise X10: `ESC [ M` + three bytes
/// offset by 32. Utf8 encoding is treated like X10 with saturation — Claude
/// Code and lazygit both request SGR, so the legacy path only serves old
/// tools whose coordinates fit the X10 byte limit anyway.
pub(crate) fn encode_wheel_event(
    direction: WheelDirection,
    encoding: vt100::MouseProtocolEncoding,
    col: u16,
    row: u16,
    count: u8,
) -> Vec<u8> {
    let btn: u8 = match direction {
        WheelDirection::Up => 64,
        WheelDirection::Down => 65,
    };
    let mut buf = Vec::with_capacity(16 * count as usize);
    for _ in 0..count {
        match encoding {
            vt100::MouseProtocolEncoding::Sgr => {
                buf.extend_from_slice(format!("\x1b[<{btn};{col};{row}M").as_bytes());
            }
            _ => {
                let cx = (32u16 + col).min(255) as u8;
                let cy = (32u16 + row).min(255) as u8;
                buf.extend_from_slice(&[0x1b, b'[', b'M', 32 + btn, cx, cy]);
            }
        }
    }
    buf
}

pub struct PseudoTerminal {
    pub parser: Arc<Mutex<vt100::Parser<PtyCallbacks>>>,
    pub writer: Arc<Mutex<Box<dyn Write + Send>>>,
    pub master: Box<dyn portable_pty::MasterPty + Send>,
    /// Flag indicating if the PTY process has exited (reader thread got EOF)
    pub exited: Arc<AtomicBool>,
    /// Set by the reader thread whenever it fed bytes to the parser; cleared
    /// by `take_output_pending()`. Lets the event loop skip frames in which
    /// no pane changed.
    output_pending: Arc<AtomicBool>,
    /// Unique per spawned PTY, see `instance_id()`.
    instance_id: usize,
    /// PID of the process spawned into the PTY, see `child_pid()`.
    child_pid: Option<u32>,
    /// Working directory the process was started in, see `launch_cwd()`.
    launch_cwd: std::path::PathBuf,
    /// Every Enter sent to the pane, see `command_records()`.
    command_records: Vec<crate::browser::pane_view::CommandRecord>,
}

/// Command start times kept per pane; older ones fall off.
const MAX_COMMAND_RECORDS: usize = 2000;

/// Current working directory of a process (the shell in the pane).
#[cfg(target_os = "linux")]
fn process_cwd(pid: u32) -> Option<std::path::PathBuf> {
    std::fs::read_link(format!("/proc/{}/cwd", pid)).ok()
}

/// Current working directory of a process (the shell in the pane).
#[cfg(target_os = "macos")]
fn process_cwd(pid: u32) -> Option<std::path::PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    let mut info: libc::proc_vnodepathinfo = unsafe { std::mem::zeroed() };
    let size = std::mem::size_of::<libc::proc_vnodepathinfo>() as libc::c_int;
    // SAFETY: the buffer is a zeroed `proc_vnodepathinfo` of exactly `size`
    // bytes; the call writes at most that much.
    let written = unsafe {
        libc::proc_pidinfo(
            pid as libc::c_int,
            libc::PROC_PIDVNODEPATHINFO,
            0,
            (&mut info as *mut libc::proc_vnodepathinfo).cast(),
            size,
        )
    };
    if written != size {
        return None;
    }
    // `vip_path` is a NUL-terminated C string split into 32 × 32 chars.
    let raw = &info.pvi_cdir.vip_path;
    // SAFETY: a `[[c_char; 32]; 32]` is 1024 contiguous bytes.
    let bytes: &[u8] = unsafe { std::slice::from_raw_parts(raw.as_ptr().cast::<u8>(), 32 * 32) };
    let len = bytes.iter().position(|&b| b == 0)?;
    (len > 0).then(|| std::path::PathBuf::from(std::ffi::OsStr::from_bytes(&bytes[..len])))
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn process_cwd(_pid: u32) -> Option<std::path::PathBuf> {
    None
}

/// Source for `PseudoTerminal::instance_id`.
static NEXT_INSTANCE_ID: AtomicUsize = AtomicUsize::new(1);

impl PseudoTerminal {
    pub fn new(
        command: &[String],
        rows: u16,
        cols: u16,
        cwd: &std::path::Path,
        scrollback_lines: usize,
    ) -> Result<Self> {
        Self::spawn(command, rows, cols, cwd, false, scrollback_lines)
    }

    /// Spawn a PTY. With `relay_program_status`, program status reports
    /// (OSC 7501) are answered and queued for the host terminal — meant for
    /// the AI pane only, and a no-op unless the startup probe found support.
    ///
    /// `scrollback_lines` is the history depth of this pane
    /// (`pty.scrollback_lines`), clamped to the range the settings dialog
    /// accepts. It is fixed for the lifetime of the PTY: a changed setting
    /// applies to panes started afterwards.
    pub fn spawn(
        command: &[String],
        rows: u16,
        cols: u16,
        cwd: &std::path::Path,
        relay_program_status: bool,
        scrollback_lines: usize,
    ) -> Result<Self> {
        let status_relay = if relay_program_status {
            crate::program_status::host_reply().map(str::to_owned)
        } else {
            None
        };
        let pty_system = NativePtySystem::default();
        let pair = pty_system.openpty(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })?;

        let parser = Arc::new(Mutex::new(vt100::Parser::new_with_callbacks(
            rows,
            cols,
            scrollback_lines.clamp(100, 100_000),
            PtyCallbacks::new(status_relay),
        )));
        let exited = Arc::new(AtomicBool::new(false));
        // Starts set so the first frame after spawning paints the pane.
        let output_pending = Arc::new(AtomicBool::new(true));
        let output_pending_clone = output_pending.clone();
        let mut reader = pair.master.try_clone_reader()?;
        let parser_clone = parser.clone();
        let exited_clone = exited.clone();

        // Spawn the command before taking the writer, so we have the slave end
        let cmd_str = &command[0];
        let args = &command[1..];
        let mut cmd = CommandBuilder::new(cmd_str);
        cmd.args(args);
        cmd.cwd(cwd);

        // Inherit all environment variables from parent process
        // This is critical for Claude CLI which needs LANG, LC_ALL, HOME, PATH, etc.
        for (key, value) in std::env::vars() {
            cmd.env(key, value);
        }

        // Override specific settings for terminal compatibility
        cmd.env("TERM", "xterm-256color");
        cmd.env("fish_features", "no-query-term");
        // Ensure UTF-8 encoding for proper character handling
        cmd.env("LANG", "en_US.UTF-8");
        cmd.env("LC_ALL", "en_US.UTF-8");

        let child = pair.slave.spawn_command(cmd)?;
        let child_pid = child.process_id();

        // We drop the child handle here, the process runs in the background.
        drop(child);

        let writer: Arc<Mutex<Box<dyn Write + Send>>> =
            Arc::new(Mutex::new(pair.master.take_writer()?));
        let writer_clone = writer.clone();

        // Spawn a background thread to read from PTY, update the parser,
        // and write back responses for terminal queries (DSR/CPR, DA)
        thread::spawn(move || {
            let mut buffer = [0u8; 4096];
            loop {
                match reader.read(&mut buffer) {
                    Ok(0) => {
                        // EOF - process has exited
                        exited_clone.store(true, Ordering::SeqCst);
                        output_pending_clone.store(true, Ordering::Release);
                        break;
                    }
                    Ok(n) => {
                        let responses = {
                            let mut parser = lock_or_recover(&parser_clone);
                            parser.process(&buffer[..n]);
                            parser.callbacks_mut().drain_responses()
                        };
                        output_pending_clone.store(true, Ordering::Release);
                        if !responses.is_empty() {
                            if let Ok(mut w) = writer_clone.lock() {
                                for response in responses {
                                    let _ = w.write_all(&response);
                                }
                                let _ = w.flush();
                            }
                        }
                    }
                    Err(_) => {
                        // Error - process probably exited
                        exited_clone.store(true, Ordering::SeqCst);
                        output_pending_clone.store(true, Ordering::Release);
                        break;
                    }
                }
            }
        });

        Ok(Self {
            parser,
            writer,
            master: pair.master,
            exited,
            output_pending,
            instance_id: NEXT_INSTANCE_ID.fetch_add(1, Ordering::Relaxed),
            child_pid,
            launch_cwd: cwd.to_path_buf(),
            command_records: Vec::new(),
        })
    }

    /// PID of the process started in this PTY (the agent CLI or the shell).
    /// The reader view uses it to find the agent's own session record.
    pub fn child_pid(&self) -> Option<u32> {
        self.child_pid
    }

    /// Directory the process was started in. Not updated when the shell or
    /// agent changes directory later.
    pub fn launch_cwd(&self) -> &std::path::Path {
        &self.launch_cwd
    }

    /// True once per batch of PTY output since the last call. The reader
    /// thread raises the flag after every `parser.process()`; the event loop
    /// drains it each iteration and only redraws when a pane reported output.
    pub fn take_output_pending(&self) -> bool {
        self.output_pending.swap(false, Ordering::AcqRel)
    }

    /// Identifies this PTY instance; never reused within the process. Lets
    /// the app notice that a pane's process was replaced.
    pub fn instance_id(&self) -> usize {
        self.instance_id
    }

    /// Program status reports (complete OSC 7501 sequences) queued since the
    /// last call. Always empty for panes spawned without the relay.
    pub fn take_host_reports(&self) -> Vec<Vec<u8>> {
        let mut parser = lock_or_recover(&self.parser);
        std::mem::take(&mut parser.callbacks_mut().pending_host_reports)
    }

    pub fn resize(&mut self, rows: u16, cols: u16) -> Result<()> {
        {
            let parser = lock_or_recover(&self.parser);
            let screen = parser.screen();
            let (curr_rows, curr_cols) = screen.size();
            if curr_rows == rows && curr_cols == cols {
                return Ok(());
            }
        }

        self.master.resize(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })?;
        let mut parser = lock_or_recover(&self.parser);
        parser.screen_mut().set_size(rows, cols);
        Ok(())
    }

    pub fn write_input(&mut self, input: &[u8]) -> Result<()> {
        // If typing, reset scrollback
        {
            let mut parser = lock_or_recover(&self.parser);
            let screen = parser.screen_mut();
            if screen.scrollback() > 0 {
                screen.set_scrollback(0);
            }
            // Enter starts a command: remember the line it was typed on and
            // when, for the reader view's timestamps. The vt100 buffer keeps
            // no times of its own.
            if input.ends_with(b"\r") && !screen.alternate_screen() {
                let (row, _) = screen.cursor_position();
                let (_, cols) = screen.size();
                let line = Self::read_screen_row(screen, row as usize, cols);
                if !line.trim().is_empty() {
                    let now = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs() as i64)
                        .unwrap_or_default();
                    if self.command_records.len() >= MAX_COMMAND_RECORDS {
                        self.command_records.remove(0);
                    }
                    self.command_records
                        .push(crate::browser::pane_view::CommandRecord {
                            line,
                            at: now,
                            // Read before the shell acts on the command, so a
                            // `cd` is still in the directory it was typed in.
                            cwd: self.child_pid.and_then(process_cwd),
                        });
                }
            }
        }
        let mut writer = lock_or_recover(&self.writer);
        writer.write_all(input)?;
        writer.flush()?;
        Ok(())
    }

    pub fn scroll_up(&self, lines: usize) {
        let mut parser = lock_or_recover(&self.parser);
        let screen = parser.screen_mut();
        let current = screen.scrollback();
        screen.set_scrollback(current + lines);
    }

    pub fn scroll_down(&self, lines: usize) {
        let mut parser = lock_or_recover(&self.parser);
        let screen = parser.screen_mut();
        let current = screen.scrollback();
        if current >= lines {
            screen.set_scrollback(current - lines);
        } else {
            screen.set_scrollback(0);
        }
    }

    /// Snapshot of the inner application's mouse-reporting state:
    /// (mouse protocol mode, encoding, alternate-screen flag).
    pub fn mouse_report_state(
        &self,
    ) -> (vt100::MouseProtocolMode, vt100::MouseProtocolEncoding, bool) {
        let parser = lock_or_recover(&self.parser);
        let screen = parser.screen();
        (
            screen.mouse_protocol_mode(),
            screen.mouse_protocol_encoding(),
            screen.alternate_screen(),
        )
    }

    /// Whether the inner application has asked for bracketed paste (DECSET 2004).
    ///
    /// Modern TUI CLIs — Claude Code, OpenCode, Pi, Codex, fish, vim — enable it
    /// so a pasted block arrives as one unit instead of as typed keystrokes.
    pub fn wants_bracketed_paste(&self) -> bool {
        lock_or_recover(&self.parser).screen().bracketed_paste()
    }

    /// Deliver pasted text to the inner application the way it asked for it.
    ///
    /// With bracketed paste enabled, the text is framed by `ESC[200~`/`ESC[201~`
    /// so the receiver treats it as one block; without it, embedded newlines act
    /// as Enter and a multi-line paste is submitted line by line — which is how
    /// a long paste ended up truncated to its first line.
    ///
    /// An end marker inside the pasted text itself is neutralized: it would end
    /// the block early and let the remainder execute as typed input.
    pub fn send_paste(&mut self, text: &str) -> Result<()> {
        if text.is_empty() {
            return Ok(());
        }
        if !self.wants_bracketed_paste() {
            return self.write_input(text.as_bytes());
        }
        let payload = strip_paste_markers(text);
        self.write_input(format!("\x1b[200~{}\x1b[201~", payload).as_bytes())
    }

    /// Forward a mouse-wheel event to the inner application.
    /// Writes directly to the PTY writer — unlike `write_input`, this must
    /// not reset the scrollback position. `col`/`row` are 1-based
    /// coordinates relative to the pane content area.
    pub fn send_mouse_wheel(
        &self,
        direction: WheelDirection,
        encoding: vt100::MouseProtocolEncoding,
        col: u16,
        row: u16,
        count: u8,
    ) -> Result<()> {
        let bytes = encode_wheel_event(direction, encoding, col, row, count);
        let mut writer = lock_or_recover(&self.writer);
        writer.write_all(&bytes)?;
        writer.flush()?;
        Ok(())
    }

    /// Forward a left-button press/drag/release to the inner application.
    /// Same writer-only path as `send_mouse_wheel` — must not reset the
    /// scrollback position. `col`/`row` are 1-based coordinates relative to
    /// the pane content area.
    pub fn send_mouse_button(
        &self,
        event: MouseButtonEvent,
        encoding: vt100::MouseProtocolEncoding,
        col: u16,
        row: u16,
    ) -> Result<()> {
        let bytes = encode_mouse_button_event(event, encoding, col, row);
        let mut writer = lock_or_recover(&self.writer);
        writer.write_all(&bytes)?;
        writer.flush()?;
        Ok(())
    }

    /// Send `count` arrow-key sequences to the PTY. Fallback for
    /// alternate-screen apps without mouse tracking (e.g. less, vim).
    pub fn send_arrow_keys(&self, direction: WheelDirection, count: u8) -> Result<()> {
        let seq: &[u8] = match direction {
            WheelDirection::Up => b"\x1b[A",
            WheelDirection::Down => b"\x1b[B",
        };
        let mut writer = lock_or_recover(&self.writer);
        for _ in 0..count {
            writer.write_all(seq)?;
        }
        writer.flush()?;
        Ok(())
    }

    /// Push cell content to line, treating empty cells as spaces.
    /// The vt100 crate returns "" for space cells (len=0), so we
    /// must fall back to ' ' to preserve whitespace between words.
    fn push_cell_content(line: &mut String, cell: &vt100::Cell) {
        let text = cell.contents();
        if text.is_empty() {
            line.push(' ');
        } else {
            line.push_str(text);
        }
    }

    /// Extract text content from specified line range (screen-relative, 0-based)
    /// Returns lines as strings with trailing whitespace trimmed
    pub fn extract_lines(&self, start: usize, end: usize) -> Vec<String> {
        let parser = lock_or_recover(&self.parser);
        let screen = parser.screen();
        let (rows, cols) = screen.size();

        let mut lines = Vec::new();
        for row in start..=end {
            if row >= rows as usize {
                break;
            }

            let mut line = String::new();
            for col in 0..cols {
                if let Some(cell) = screen.cell(row as u16, col) {
                    Self::push_cell_content(&mut line, cell);
                }
            }
            // Trim trailing whitespace but preserve leading
            lines.push(line.trim_end().to_string());
        }

        lines
    }

    /// Extract the last `count` lines from the most recent terminal output.
    /// Temporarily sets scrollback to 0 to access the bottom of the buffer,
    /// then restores the original scrollback position.
    pub fn extract_last_n_lines(&self, count: usize) -> Vec<String> {
        let mut parser = lock_or_recover(&self.parser);
        let screen = parser.screen_mut();

        // Save and reset scrollback to see most recent output
        let saved = screen.scrollback();
        screen.set_scrollback(0);

        let (rows, cols) = screen.size();
        let start_row = (rows as usize).saturating_sub(count);

        let mut lines = Vec::new();
        for row in start_row..rows as usize {
            let mut line = String::new();
            for col in 0..cols {
                if let Some(cell) = screen.cell(row as u16, col) {
                    Self::push_cell_content(&mut line, cell);
                }
            }
            lines.push(line.trim_end().to_string());
        }

        // Restore original scrollback position
        screen.set_scrollback(saved);
        lines
    }

    /// Extract the entire buffer (scrollback history + visible screen) as
    /// trimmed lines, oldest first. Unlike `extract_last_n_lines`, this reaches
    /// beyond the visible pane height into the full scrollback buffer.
    /// Cursor row, Unix time and shell directory of every Enter sent to the
    /// pane, oldest first.
    pub fn command_records(&self) -> &[crate::browser::pane_view::CommandRecord] {
        &self.command_records
    }

    pub fn extract_all_lines(&self) -> Vec<String> {
        let mut parser = lock_or_recover(&self.parser);
        Self::collect_buffer_lines(parser.screen_mut())
    }

    /// Collect the whole grid (history then live screen) as trimmed lines.
    ///
    /// vt100's `cell(row, col)` is relative to the current scrollback offset,
    /// so the history is read in non-overlapping windows of `rows` lines: at
    /// offset `history - start`, visible row 0 == history line `start`.
    fn collect_buffer_lines(screen: &mut vt100::Screen) -> Vec<String> {
        let saved = screen.scrollback();
        let (rows, cols) = screen.size();
        let rows = rows as usize;
        if rows == 0 {
            return Vec::new();
        }

        // set_scrollback clamps to the real fill level, so reading it back
        // after requesting the max yields the true history depth.
        screen.set_scrollback(usize::MAX);
        let history = screen.scrollback();

        let mut lines = Vec::with_capacity(history + rows);
        let mut start = 0;
        while start < history {
            screen.set_scrollback(history - start);
            let take = (history - start).min(rows);
            for row in 0..take {
                lines.push(Self::read_screen_row(screen, row, cols));
            }
            start += rows;
        }

        // Live visible screen sits at offset 0.
        screen.set_scrollback(0);
        for row in 0..rows {
            lines.push(Self::read_screen_row(screen, row, cols));
        }

        screen.set_scrollback(saved);
        lines
    }

    /// Read a single visible row (at the current scrollback offset) as a
    /// trailing-trimmed string.
    fn read_screen_row(screen: &vt100::Screen, row: usize, cols: u16) -> String {
        let mut line = String::new();
        for col in 0..cols {
            if let Some(cell) = screen.cell(row as u16, col) {
                Self::push_cell_content(&mut line, cell);
            }
        }
        line.trim_end().to_string()
    }

    /// Extract text content from character-level selection range
    /// (start_row, start_col) to (end_row, end_col) - all 0-based
    /// For multi-line selections:
    /// - First line: from start_col to end of line
    /// - Middle lines: entire line
    /// - Last line: from start to end_col
    pub fn extract_char_range(
        &self,
        start_row: usize,
        start_col: usize,
        end_row: usize,
        end_col: usize,
    ) -> String {
        let parser = lock_or_recover(&self.parser);
        let screen = parser.screen();
        let (rows, cols) = screen.size();

        let mut result = String::new();

        for row in start_row..=end_row {
            if row >= rows as usize {
                break;
            }

            let col_start = if row == start_row { start_col } else { 0 };
            let col_end = if row == end_row {
                end_col.min(cols as usize)
            } else {
                cols as usize
            };

            let mut line = String::new();
            for col in col_start..col_end {
                if col >= cols as usize {
                    break;
                }
                if let Some(cell) = screen.cell(row as u16, col as u16) {
                    Self::push_cell_content(&mut line, cell);
                }
            }

            // Trim trailing whitespace for middle/last lines, but not leading
            if row == end_row {
                result.push_str(line.trim_end());
            } else {
                result.push_str(line.trim_end());
                result.push('\n');
            }
        }

        result
    }

    /// Get the current visible cursor row (0-based)
    pub fn cursor_row(&self) -> u16 {
        let parser = lock_or_recover(&self.parser);
        let screen = parser.screen();
        screen.cursor_position().0
    }

    /// Get current scrollback offset
    pub fn scrollback(&self) -> usize {
        let parser = lock_or_recover(&self.parser);
        parser.screen().scrollback()
    }

    /// Set scrollback position by ratio (0.0 = top/max scrollback, 1.0 = bottom/current)
    pub fn set_scrollback_position(&self, ratio: f64) {
        let max_scrollback = 1000usize;
        let target = ((1.0 - ratio) * max_scrollback as f64) as usize;
        let mut parser = lock_or_recover(&self.parser);
        let screen = parser.screen_mut();
        screen.set_scrollback(target);
    }

    /// Check if the PTY process has exited
    pub fn has_exited(&self) -> bool {
        self.exited.load(Ordering::SeqCst)
    }
}

/// Remove bracketed-paste markers from text that is about to be sent inside a
/// bracketed-paste block. A `ESC[201~` in the payload would close the block
/// early, so everything after it would be interpreted as typed input.
///
/// Removing the marker strings alone is not enough — the replacement is not
/// idempotent: `ESC[20` + `ESC[201~` + `1~` collapses into a fresh end marker.
/// So after the markers, every remaining ESC and C1 CSI (`U+009B`) is dropped
/// too, which makes it impossible for any marker to survive.
pub(crate) fn strip_paste_markers(text: &str) -> String {
    text.replace("\x1b[200~", "")
        .replace("\x1b[201~", "")
        .chars()
        .filter(|&c| c != '\x1b' && c != '\u{9b}')
        .collect()
}

/// Drop control characters from text that is typed into a PTY, keeping only
/// `\n` and `\t`. The inner application's line editor acts on control bytes
/// (Ctrl-U, Ctrl-C, ESC sequences, CR as Enter) before any shell quoting is
/// parsed, so untrusted text — file content, file names — must not carry them.
pub(crate) fn strip_control_chars(text: &str) -> String {
    text.chars()
        .filter(|&c| c == '\n' || c == '\t' || !c.is_control())
        .collect()
}

#[cfg(test)]
mod tests {
    fn relay_parser(host: Option<&str>) -> vt100::Parser<super::PtyCallbacks> {
        vt100::Parser::new_with_callbacks(
            24,
            80,
            0,
            super::PtyCallbacks::new(host.map(str::to_owned)),
        )
    }

    #[test]
    fn program_status_query_is_answered_with_the_host_reply() {
        let mut parser = relay_parser(Some("?:states=idle"));
        parser.process(b"\x1b]7501;?\x1b\\");
        assert_eq!(
            parser.callbacks_mut().drain_responses(),
            vec![b"\x1b]7501;?:states=idle\x1b\\".to_vec()]
        );
    }

    #[test]
    fn program_status_reports_are_queued_for_the_host() {
        let mut parser = relay_parser(Some("?:states=idle"));
        parser.process(b"\x1b]7501;state=working:app=claude-code\x07text");
        assert_eq!(
            std::mem::take(&mut parser.callbacks_mut().pending_host_reports),
            vec![b"\x1b]7501;state=working:app=claude-code\x1b\\".to_vec()]
        );
        assert!(parser.callbacks_mut().drain_responses().is_empty());
    }

    #[test]
    fn without_relay_program_status_is_ignored() {
        let mut parser = relay_parser(None);
        parser.process(b"\x1b]7501;?\x1b\\\x1b]7501;state=idle\x1b\\");
        assert!(parser.callbacks_mut().drain_responses().is_empty());
        assert!(parser.callbacks_mut().pending_host_reports.is_empty());
    }

    #[test]
    fn paste_markers_inside_the_payload_are_removed() {
        // Otherwise the embedded end marker closes the block and the rest of
        // the paste executes as typed input.
        let text = "safe\x1b[201~rm -rf /\x1b[200~more";
        assert_eq!(super::strip_paste_markers(text), "saferm -rf /more");
    }

    #[test]
    fn plain_text_survives_paste_marker_stripping() {
        let text = "line one\nline two\n";
        assert_eq!(super::strip_paste_markers(text), text);
    }

    #[test]
    fn nested_paste_markers_cannot_reassemble_an_end_marker() {
        // A single-pass replace would turn this into `ESC[201~`.
        let text = "a\x1b[20\x1b[201~1~b";
        let out = super::strip_paste_markers(text);
        assert!(!out.contains('\x1b'), "no ESC may survive: {out:?}");
        assert!(!super::strip_paste_markers("x\u{9b}201~y").contains('\u{9b}'));
    }

    #[test]
    fn control_chars_are_stripped_except_newline_and_tab() {
        let text = "a\x15b\x03c\x1b[31md\re\x7ff\u{9b}g\n\th";
        assert_eq!(super::strip_control_chars(text), "abc[31mdefg\n\th");
    }

    use super::*;

    /// The configured depth reaches the parser: 2500 lines survive in a
    /// pane with room for 3000, where the former fixed 1000 would have cut
    /// the first 1500.
    #[cfg(unix)]
    #[test]
    fn scrollback_depth_comes_from_the_caller() {
        let cmd = vec![
            "/bin/sh".to_string(),
            "-c".to_string(),
            "seq 1 2500".to_string(),
        ];
        let pty = PseudoTerminal::new(&cmd, 24, 80, std::path::Path::new("/"), 3000).unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let mut lines = Vec::new();
        while std::time::Instant::now() < deadline {
            lines = pty.extract_all_lines();
            if pty.has_exited() && lines.iter().any(|l| l == "2500") {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(lines.iter().any(|l| l == "1"), "first line was dropped");
        assert!(lines.iter().any(|l| l == "2500"));
    }

    #[test]
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    fn process_cwd_reads_the_working_directory_of_a_process() {
        let own = std::env::current_dir().unwrap().canonicalize().unwrap();
        let read = process_cwd(std::process::id())
            .unwrap()
            .canonicalize()
            .unwrap();
        assert_eq!(read, own);
    }

    #[test]
    fn collect_buffer_lines_reads_full_scrollback() {
        // 4 visible rows, 20 cols, 100 lines of scrollback capacity.
        let mut parser = vt100::Parser::new(4, 20, 100);
        // Write 10 lines: 6 scroll into history, 4 stay on the visible screen.
        for i in 0..10 {
            parser.process(format!("line{i}\r\n").as_bytes());
        }

        let lines = PseudoTerminal::collect_buffer_lines(parser.screen_mut());

        // All ten lines must be recovered in order, even those scrolled out of
        // the visible 4-row window.
        let got: Vec<String> = lines.into_iter().filter(|l| !l.is_empty()).collect();
        let expected: Vec<String> = (0..10).map(|i| format!("line{i}")).collect();
        assert_eq!(got, expected);
    }

    // --- mouse-wheel forwarding ---

    #[test]
    fn mouse_mode_default_is_none() {
        let parser = vt100::Parser::new(24, 80, 0);
        let screen = parser.screen();
        assert_eq!(screen.mouse_protocol_mode(), vt100::MouseProtocolMode::None);
        assert_eq!(
            screen.mouse_protocol_encoding(),
            vt100::MouseProtocolEncoding::Default
        );
        assert!(!screen.alternate_screen());
    }

    #[test]
    fn mouse_mode_sgr_button_motion_detected() {
        // DECSET 1002 + 1006 — exactly what Claude Code CLI and lazygit send.
        let mut parser = vt100::Parser::new(24, 80, 0);
        parser.process(b"\x1b[?1002h\x1b[?1006h");
        assert_eq!(
            parser.screen().mouse_protocol_mode(),
            vt100::MouseProtocolMode::ButtonMotion
        );
        assert_eq!(
            parser.screen().mouse_protocol_encoding(),
            vt100::MouseProtocolEncoding::Sgr
        );
    }

    #[test]
    fn alternate_screen_detected_without_mouse_mode() {
        let mut parser = vt100::Parser::new(24, 80, 0);
        parser.process(b"\x1b[?1049h");
        assert!(parser.screen().alternate_screen());
        assert_eq!(
            parser.screen().mouse_protocol_mode(),
            vt100::MouseProtocolMode::None
        );
    }

    #[test]
    fn encode_sgr_wheel_up() {
        let bytes = encode_wheel_event(
            WheelDirection::Up,
            vt100::MouseProtocolEncoding::Sgr,
            5,
            10,
            1,
        );
        assert_eq!(bytes, b"\x1b[<64;5;10M".to_vec());
    }

    #[test]
    fn encode_sgr_wheel_down_count3() {
        let bytes = encode_wheel_event(
            WheelDirection::Down,
            vt100::MouseProtocolEncoding::Sgr,
            1,
            1,
            3,
        );
        assert_eq!(bytes, b"\x1b[<65;1;1M".repeat(3));
    }

    #[test]
    fn encode_x10_wheel_up() {
        let bytes = encode_wheel_event(
            WheelDirection::Up,
            vt100::MouseProtocolEncoding::Default,
            3,
            2,
            1,
        );
        // 32+64=0x60 button, 32+3=0x23 col, 32+2=0x22 row
        assert_eq!(bytes, vec![0x1b, b'[', b'M', 0x60, 0x23, 0x22]);
    }

    #[test]
    fn encode_sgr_left_press_and_release() {
        let press = encode_mouse_button_event(
            MouseButtonEvent::Press,
            vt100::MouseProtocolEncoding::Sgr,
            12,
            34,
        );
        assert_eq!(press, b"\x1b[<0;12;34M".to_vec());
        let release = encode_mouse_button_event(
            MouseButtonEvent::Release,
            vt100::MouseProtocolEncoding::Sgr,
            12,
            34,
        );
        assert_eq!(release, b"\x1b[<0;12;34m".to_vec());
    }

    #[test]
    fn encode_sgr_left_drag_sets_motion_bit() {
        let bytes = encode_mouse_button_event(
            MouseButtonEvent::Drag,
            vt100::MouseProtocolEncoding::Sgr,
            2,
            3,
        );
        assert_eq!(bytes, b"\x1b[<32;2;3M".to_vec());
    }

    #[test]
    fn encode_x10_left_press_and_release() {
        let press = encode_mouse_button_event(
            MouseButtonEvent::Press,
            vt100::MouseProtocolEncoding::Default,
            3,
            2,
        );
        // 32+0=0x20 button, 32+3=0x23 col, 32+2=0x22 row
        assert_eq!(press, vec![0x1b, b'[', b'M', 0x20, 0x23, 0x22]);
        let release = encode_mouse_button_event(
            MouseButtonEvent::Release,
            vt100::MouseProtocolEncoding::Default,
            3,
            2,
        );
        // X10 has no release button number: 32+3=0x23
        assert_eq!(release, vec![0x1b, b'[', b'M', 0x23, 0x23, 0x22]);
    }

    #[test]
    fn mode_reports_matches_protocol_capabilities() {
        use vt100::MouseProtocolMode as Mode;
        // Tracking off: nothing is forwarded.
        assert!(!mode_reports(Mode::None, MouseButtonEvent::Press));
        // X10: press only.
        assert!(mode_reports(Mode::Press, MouseButtonEvent::Press));
        assert!(!mode_reports(Mode::Press, MouseButtonEvent::Release));
        assert!(!mode_reports(Mode::Press, MouseButtonEvent::Drag));
        // VT200: press and release, but no motion.
        assert!(mode_reports(Mode::PressRelease, MouseButtonEvent::Release));
        assert!(!mode_reports(Mode::PressRelease, MouseButtonEvent::Drag));
        // 1002/1003 want motion too — this is what Claude Code requests.
        assert!(mode_reports(Mode::ButtonMotion, MouseButtonEvent::Drag));
        assert!(mode_reports(Mode::AnyMotion, MouseButtonEvent::Drag));
    }

    #[test]
    fn encode_x10_saturates_large_coordinates() {
        let bytes = encode_wheel_event(
            WheelDirection::Down,
            vt100::MouseProtocolEncoding::Default,
            500,
            300,
            1,
        );
        assert_eq!(bytes, vec![0x1b, b'[', b'M', 0x61, 0xff, 0xff]);
    }
}
