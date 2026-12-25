# Usage Guide / Bedienungsanleitung

**[English](#english) | [Deutsch](#deutsch)**

---

<a name="english"></a>
## English

### Keyboard Shortcuts

#### Global (work everywhere, including terminals)
| Key | Action |
|-----|--------|
| Ctrl+Q | Quit (Ctrl+C goes to the pane, e.g. to stop a command) |
| Ctrl+P | Fuzzy Finder |
| Ctrl+O | Open Markdown Preview (path dialog with tab-complete) |
| Ctrl+X | Export Markdown as MD/PDF (format chooser + target path) |
| Shift+F2 | Open in External Editor (Preview file when Preview active, otherwise FileBrowser selection; configure in Settings Shift+F8) |
| Ctrl+V | Paste from clipboard (in input dialogs) |
| Ctrl+Shift+W | Setup Wizard |
| F1 | Toggle File Browser |
| F2 | Toggle Preview Pane |
| F3 | Maximize/Restore Preview (fullscreen editor) |
| F4 | Focus Claude Code |
| F5 | Toggle LazyGit (restarts in current directory) |
| F6 | Toggle User Terminal (syncs to current directory) |
| F7 | Claude Settings (~/.claude) |
| F8 | Open the AI backend menu — Claude / Codex / Antigravity / OpenCode / Pi / Ollama variants. F8 or ↑↓/j k moves the highlight, Enter opens that CLI's startup screen and respawns the AI pane, Esc cancels |
| Space | In the startup chooser only: tick *Remember choice* — later starts skip the chooser and resume the last-used CLI. Re-enable via Settings → General → *Ask for AI CLI at Startup* |
| Shift+F8 | Settings |
| F9 | File Menu (File Browser) / Copy last command block (Terminal) or last N lines (Claude, LazyGit) |
| Shift+F9 | Copy last N lines with interactive count input (Terminal panes) |
| Shift+F4 | Reader view: open the pane content as a readable page in the browser (AI pane and Terminal pane) |
| Ctrl+F4 | Copy dialog (same as the **Copy** button in the pane's top border): plain text to the clipboard (AI pane, Preview; in the Terminal pane `Ctrl+B y`) |

In a backend startup screen, `Tab` / `Shift+Tab` changes the section, arrow keys change the selected option, and text can be entered directly in Model or Agent sections. `Enter` starts with the displayed selections; `Esc` starts with configured defaults. Claude's startup screen can be switched off in Settings → General → *Show Claude Start Dialog*: Claude then starts straight away with the values last confirmed there with `Enter` for the project it was launched in.

#### Settings / Input Dialogs (when editing a text field)
| Key | Action |
|-----|--------|
| ← / → | Move cursor one character |
| Home / End | Jump to start / end of line |
| Backspace | Delete character before cursor |
| Delete | Delete character at cursor |
| Ctrl+V / Cmd+V | Paste from clipboard |
| Ctrl+C / Esc | Cancel editing |
| Enter | Confirm value |
| F10 | About |
| F12 | Help |
| Esc | Close Dialogs/Help |
| Alt+Shift+Left | Shrink File Browser width |
| Alt+Shift+Right | Grow File Browser width |
| Alt+Shift+Up | Shrink Claude pane height |
| Alt+Shift+Down | Grow Claude pane height |

#### Pane Resizing (Mouse)
Drag pane borders to resize interactively. Changes are saved automatically.

#### Context-specific (FileBrowser/Preview only)
| Key | Action |
|-----|--------|
| ? | Help (not in terminals) |

#### File Browser
| Key | Action |
|-----|--------|
| j/k, Up/Down | Navigate |
| PageUp/PageDown | Move one page |
| Home/End, g/G | First / last entry |
| Enter, Right, l | Directory: expand/collapse. File: focus the preview |
| Backspace, Left, h | Collapse directory, or jump to the parent |
| L | Make the selected directory the tree root |
| H | Move the tree root up one level |
| Click on ▶/▼ or folder icon | Expand/collapse directory |
| Double-click | Expand/collapse directory (`file_browser.double_click_ms`, default 300) |
| . | Toggle hidden files |
| o | Open in browser |
| O | Open the selected directory in Finder (a folder with an extension, e.g. `.app`, is only shown there, not started) |
| F9 → g | Go to path |

New files and directories (F9 → n / N) are created in the selected directory,
or next to the selected file.

#### Remote check at startup
With **Settings (F8) → General → Check Git Remote at Startup** switched on
(`git.check_on_startup: true`), the workbench fetches the repository it was
started in once per start and offers a pull when the branch is behind. It is
off by default because a fetch runs that repository's own git configuration.
Browsing into other repositories never fetches unless `git.auto_fetch` is set.

#### Preview Pane (Read-Only)
| Key | Action |
|-----|--------|
| j/k, Up/Down | Scroll 1 line |
| PageUp/Down | Scroll 10 lines |
| Home/End | Jump to start/end |
| h/l | Scroll horizontally (left/right) |
| Shift+Scroll | Horizontal scroll with mouse wheel |
| E | Enter edit mode |
| Ctrl+S | Enter selection mode |

#### Search & Replace
| Key | Action |
|-----|--------|
| / or Ctrl+F | Start search |
| Ctrl+H | Search & Replace (Edit mode) |
| Tab | Switch Find/Replace fields |
| Ctrl+N / Ctrl+P | Navigate matches |
| Ctrl+I | Toggle case sensitivity |
| Enter | Confirm / Replace current |
| Ctrl+R | Replace all matches |
| Esc | Close search |

#### Editor (Edit Mode)
| Key | Action |
|-----|--------|
| Ctrl+S | Save |
| Ctrl+A | Toggle Autosave on/off |
| Ctrl+Z | Undo last change |
| Ctrl+Shift+Z | Redo |
| Ctrl+C / Cmd+C | Copy selection, or current line if nothing selected |
| Ctrl+X / Cmd+X | Cut selection, or current line if nothing selected |
| Ctrl+V / Cmd+V | Paste from clipboard |
| Ctrl+Y | Delete current line |
| Shift+Arrow | Extend selection |
| Esc | Exit (autosave if enabled, otherwise confirm) |

Note: `Ctrl+C` and `Ctrl+X` without an active selection operate on the current line. `Ctrl+X` only triggers the export dialog in ReadOnly mode or FileBrowser — not in Edit mode.

**Autosave Behavior:**
- When autosave is ON, changes are saved automatically on: Esc (exit edit), file switch, directory change
- Preview title shows `[AUTO]` tag when autosave is active in edit mode
- Footer button shows `Auto:ON` / `Auto:OFF` to indicate current state
- Footer right side shows `AUTO:ON` (green) or `AUTO:OFF` (dim) permanently
- After autosave triggers, footer briefly shows `✓ SAVED` (green flash, 2s)
- Toggle via Ctrl+A in edit mode or Shift+F8 Settings

**Horizontal Scrolling:** Use `h`/`l` keys or `Shift+Scroll` for horizontal scrolling in Edit mode.

**Mouse:** Click/drag vertical and horizontal scrollbars for navigation.

#### Terminal Panes
| Key | Action |
|-----|--------|
| Shift+Enter | Insert newline in AI pane (F4) — requires kitty keyboard protocol support in your terminal (iTerm2 3.5+, Kitty, WezTerm, Ghostty, Alacritty ≥0.13). Also works when an iTerm2 key binding from Claude Code's `/terminal-setup` intercepts the key (it sends a bare LF, which the AI pane maps to a newline since v1.7.1). Troubleshoot with `ai-workbench --key-diag` |
| Alt+Enter | Insert newline in AI pane (F4) |
| Ctrl+J | Insert newline in AI pane (F4) |
| \\ + Enter | Insert newline in Claude Code (F4) — universal fallback for terminals without Shift+Enter support (e.g. Terminal.app) |
| Ctrl+S | Start selection |
| F9 | Copy last command block (Terminal, full scrollback) or last N visible lines (Claude/LazyGit, N = `pty.copy_lines_count`, default 50) |
| Shift+F9 | Copy last N lines with interactive count input |
| Shift+PgUp/PgDn | Scroll 10 lines |
| Shift+Up/Down | Scroll 1 line |
| Alt+Left/Right | Word navigation |
| PageUp | Jump to line start (Home) |
| PageDown | Jump to line end (End) |

**Mouse-wheel scrolling:** When the inner application has mouse tracking enabled (Claude Code fullscreen renderer, LazyGit), wheel events are forwarded to the application so it scrolls its own view. On the alternate screen without mouse tracking (e.g. `less`, `vim`), arrow keys are sent instead. Otherwise (plain shell) the wheel scrolls the local scrollback buffer as before. `Shift+PgUp/PgDn` always scrolls the local scrollback.

#### Copy Button (Ctrl+F4, Ctrl+B y)

The AI pane, the Terminal and the preview carry a **Copy** button on the right
of their top border. A click (or `Ctrl+F4`; in the Terminal pane `Ctrl+B y`,
since its keys go to the shell) opens a dialog that puts **plain text** on the
clipboard — no formatting, no timestamps. It is a path of its own: the reader
view (Shift+F4) is unchanged.

- **AI pane and Terminal:** the same list as the reader view — everything or
  chosen turns/commands, grouped, with the time filter. In the Terminal the
  command blocks are copied as they stood in the pane. In the AI pane the
  **Copy** row picks what goes in (`c` cycles, the options are clickable):
  - **Code** (default) — the fenced code blocks of the agent's answers and
    the code of its tool calls (shell commands, scripts, written files, edit
    replacements), in session order, each as a Markdown code block with its
    language. A tool call's block has a caption naming the tool and what the
    call did, e.g. `**Bash** · Run the tests`. Calls that failed, were
    rejected or were interrupted are left out.
  - **Answers** — the agent's final answer of each turn as Markdown, without
    prompts, tool calls and the short notes it writes between them. The mode
    for passing an answer on.
  - **Everything** — prompts quoted with `> `, answers as Markdown source and
    tool calls as one line each.

  With more than one turn, *Code* and *Answers* put a heading
  `## date time · prompt` above each turn.
- **Preview:** *Marked selection* (when a block is marked, then preselected;
  without one, *Last mouse selection* offers what you last selected with the
  mouse in this file, until the file is left or reloaded or the dialog has
  copied something), *Visible lines*, *Whole file* or *Lines from–to*. Typing digits fills the
  line fields, `Tab` or `←`/`→` switches between them. In a rendered Markdown
  preview the line numbers count the rendered lines; *Whole file* copies the
  Markdown source.
- `Enter` copies, `Esc` cancels; rows, fields and the footer are clickable.
  The footer confirms what was copied — in the AI pane where the code came
  from, e.g. *Copied 10 blocks from tool calls — the answers have no code
  blocks (c: Answers)*, otherwise the number of lines.

#### Reader View (Shift+F4, Ctrl+B o)

Terminal output and agent answers are hard to read inside a narrow pane. The
reader view opens the content of the focused pane as a formatted page in the
browser — the same way `o` previews a file.

- **AI pane (Claude Code):** the page is built from the session transcript
  Claude Code writes itself, so answers appear as rendered Markdown with
  headings, tables and code blocks. Tool calls are collapsed to one line each
  and can be expanded individually or all at once.
- **Terminal pane:** the scrollback (as deep as `pty.scrollback_lines`,
  default 1000; Settings → General) is split into blocks of
  command and output at each shell prompt.
- **Copy buttons:** every code block and every output block has one. On a
  command line the button copies the command without the prompt glyph; on an
  agent answer **Copy Markdown** copies the Markdown source.
- **What to export:** a selection dialog lists the content in groups.
  **Export everything** is preselected, so a plain Enter exports the whole
  pane. **Export selection** takes only what is ticked:
  - AI pane: one entry per turn (one of your messages plus everything the
    agent answered), with its time and the first line of your prompt. Turns
    are grouped by working directory and git branch; a compaction of the
    session starts a new group.
  - Terminal pane: one entry per command, grouped by the shell's working
    directory when the command was entered.
  - Keys: ↑↓ move, Space ticks the row (a group ticks all its entries), `a` /
    `n` all / none, ←→ fold a group, `t` cycles the time filter **All / Last
    hour / Today**, Enter exports, Esc cancels. Everything is clickable; the
    wheel moves the cursor.
  - The time filter applies to both choices. Entries without a known time
    pass only **All**.
- **Timestamps:** every message (AI pane) and every command (Terminal pane)
  shows when it was written or entered. The terminal buffer keeps no times of
  its own: the pane notes them from the moment it starts, so commands from
  before, or one that wraps over several lines, show none.
- **Group headings:** when the content has more than one group, the page
  repeats the group names as headings.
- **Text size and theme:** the **Look** row of the selection dialog sets the
  theme (`auto`, `light`, `dark`, `sepia`; `auto` follows the system) and the
  text size — `v` cycles the theme, `+` / `-` change the size by one pixel
  (10–32 px), and the options are clickable. The choice is saved right away
  and applies to every browser page the workbench opens: the reader view and
  the `o` preview of Markdown and source files. The same values are in
  Settings → Document (**Browser Page Font Size**, default `17px`, and
  **Browser Page Theme**), in `config.yaml` as `document.reader.font_size` and
  `document.reader.theme`. On the page, **A−** / **A+** and the theme list
  change both for the open view only.
- **`o` preview:** Markdown and source files opened with `o` use the same
  page: theme, text size, margins, toolbar and copy buttons. Source code is
  coloured to match each theme.
- Your own messages are rendered as Markdown as well; their line breaks stay
  as typed.

In the Terminal pane keys go to the shell, so the shortcut there is
`Ctrl+B o`; `Shift+F4` works in the AI pane (and in the Terminal pane when the
prefix key is switched off).

Limits: other agents (OpenCode, Pi, Codex, Antigravity) have no transcript
reader yet — for them, and for full-screen programs in the Terminal pane, the
page shows the text currently on the pane's screen. If the configured Claude
command is a wrapper script, the session is picked as the most recent one of
the project and the page says so.

The page contains whatever was in the pane, including anything confidential
that was printed there. Locally it is a temporary file that is deleted when
the workbench exits. Over SSH without file transfer a copy is kept as
`<export dir>/.preview/terminal.html` or `agent.html` (overwritten each time,
not deleted) — remove it yourself if the content is sensitive.

#### User Terminal Prefix Key (F6, Ctrl+B)

In the **User Terminal pane (F6)** all keys — including **F1–F12** and **Ctrl+X / Ctrl+S / Ctrl+O / Ctrl+P / Ctrl+E** — are sent straight to the running program, so full-screen TUIs like **nano**, **mc** (Midnight Commander) and **vim** work correctly. Workbench commands are reached through a tmux-style prefix:

| Key | Action |
|-----|--------|
| Ctrl+B 1 / 2 / 3 | Toggle File Browser / Preview / Maximize Preview |
| Ctrl+B 4 / 5 / 6 | Focus Claude / Toggle LazyGit / Toggle Terminal |
| Ctrl+B ? (or h) | Help |
| Ctrl+B s | Start terminal selection |
| Ctrl+B c | Copy last command output |
| Ctrl+B o | Reader view of the terminal content in the browser |
| Ctrl+B y | Copy dialog (same as the Copy button) |
| Ctrl+B Ctrl+B | Send a literal Ctrl+B to the terminal |
| Ctrl+Q | Quit Workbench (always reserved, never passed through) |

While the prefix is armed, the footer shows the available commands. This only affects the **User Terminal** — the **Claude** and **LazyGit** panes keep the regular shortcuts. Set `pty.terminal_prefix: ""` (or `"none"`) in `config.yaml` to disable passthrough and restore the legacy behavior; the default is `"ctrl+b"`.

#### Selection Mode (Ctrl+S in Terminal/Preview)
| Key | Action |
|-----|--------|
| j/k, Up/Down | Adjust selection |
| Shift+Up/Down | Adjust by 5 lines |
| g / G | Jump to buffer start/end |
| Enter / y | Copy to Claude |
| Ctrl+C | Copy to System Clipboard |
| Esc | Cancel |

#### F9 Copy Output (Terminal Panes)

Press **F9** to copy terminal output directly to the system clipboard. A green **„✓ N lines"** flash appears in the footer for 2 seconds.

- **Terminal pane (F6):** copies the **whole last command block** — from the last shell prompt to the bottom — read from the *full scrollback*, so older lines that scrolled off-screen are included. When no prompt boundary can be detected, it falls back to the last N lines of the full buffer.
- **Claude Code (F4) / LazyGit (F5):** copies the last **N visible lines** (these panes are TUI apps without a regular scrollback).

Configure the fallback/visible line count in `config.yaml`:
```yaml
pty:
  copy_lines_count: 50  # Default: 50. Increase for longer outputs (e.g. 100, 200)
```

Press **Shift+F9** to open an input dialog where you can enter a custom line count. The dialog pre-fills with the configured default value.

**Note:** F9 in the File Browser still opens the File Menu — the key is context-sensitive.

#### Dialog Input Fields
| Key | Action |
|-----|--------|
| Left/Right | Move cursor |
| Home/End | Jump to start/end |
| Backspace | Delete before cursor |
| Delete | Delete at cursor |
| Enter | Confirm |
| Esc | Cancel |

### Claude Fullscreen Mode

When all upper panes (File Browser, Preview, LazyGit, Terminal) are hidden, Claude Code automatically uses the full screen. Toggle panes with F1, F2, F5, F6 to enter/exit fullscreen mode.

### Claude Startup Dialog

At startup, a dialog lets you pre-configure Claude Code in three sections: **Permission Mode** (6 modes incl. `auto`), **Model** (Fable/Opus/Sonnet/Haiku) and **Effort** (low…max). Everything works with the keyboard or the mouse.

| Input | Action |
|-------|--------|
| Tab / Shift+Tab | Switch between sections |
| ↑/↓ or k/j | Navigate items in Permission list |
| ←/→ or ↑/↓ | Select radio option in Model/Effort |
| Click on an option | Select it |
| Double-click on a permission mode | Select it and start |
| Enter / click **Starten** | Start and remember the selection for this project |
| Esc / click **Gemerkte Werte** | Start with the remembered values, save nothing |

A click outside the dialog does nothing.

The selection is remembered **per project** — the git repository the workbench was launched in (the nearest directory above containing `.git`), or the launch directory if there is none. It is stored in `~/.config/ai-workbench/session.yaml` under `projects`, never inside the project. A project opened for the first time starts with the most recent choice made anywhere, which is also kept in `config.yaml` under `claude.*` (`default_permission_mode`, `default_model`, `default_effort`).

Session name and worktree are no longer part of the dialog (since v1.18.0); `default_session_name` and `default_worktree` in `config.yaml` are ignored. To start Claude with `--name` or `--worktree`, add the flag to `pty.claude_command`.

**Permission Modes (6):** `default`, `acceptEdits`, `auto`, `plan`, `bypassPermissions`, `dangerouslySkip`. The new `auto` mode lets Claude check each tool call for risky actions and prompt injection before executing — ideal for long-running tasks.

**Model:** the options `Fable`/`Opus`/`Sonnet`/`Haiku` map to the CLI `--model` aliases, which always resolve to the newest model of each tier (no version pinning). `CLI-Default` passes no `--model` flag.

**Daily Claude update:** on the first launch of each day, ai-workbench runs `claude update` as a detached background process (transparent — output goes to the update log, not the TUI) so the Claude CLI stays current. Tracked per-day in `session.yaml` (`last_claude_update`); disable with `claude.daily_update: false`.

### File Browser Features

#### Git Status Integration
Color-coded indicators show file status:
- **Yellow (?)**: Untracked
- **Orange (M)**: Modified
- **Green (+)**: Staged
- **Gray (·)**: Ignored
- **Red (!)**: Conflict

The status bar shows file size, modification date, and git branch info.

#### File Menu (F9)
| Key | Action |
|-----|--------|
| n | New File |
| N | New Directory |
| r | Rename |
| u | Duplicate |
| c | Copy to... |
| m | Move to... |
| d | Delete |
| x | Export Markdown/PDF (format chooser for Markdown files) |
| y | Copy absolute path |
| Y | Copy relative path |
| g | Go to path |
| i | Add to .gitignore |
| p | Git pull (asks first; works regardless of `git.auto_fetch`) |

### Browser Preview (o key)
Open files in external applications:
- **HTML/HTM**: Direct browser opening
- **Markdown**: Opens as the reader page — theme and text size from Settings → Document
- **PDF**: Opens in default PDF viewer
- **Images**: PNG, JPG, GIF, SVG, WebP in system viewer
- **Code files**: 500+ languages with syntax highlighting (Rust, Python, JS, Go, etc.)
- **Config files**: TOML, INI, CONF, CFG, ENV, YAML, JSON, XML, Properties, and more
- **Text files**: LOG, CSV, TSV, and other plain text files
- **O (Shift+O)**: Open directory in Finder/file manager

### Terminal Selection Mode

#### Keyboard Selection (Ctrl+S)
1. Press Ctrl+S in any terminal pane
2. Use j/k or arrows to adjust selection
3. Shift+Up/Down for 5-line jumps
4. g/G to jump to start/end of buffer
5. Enter or y to copy to Claude, Ctrl+C to copy to System Clipboard
6. Esc to cancel

#### Dialogs and Menus (Mouse)

Every dialog can be operated with the mouse as well as with the keyboard.

| Dialog | Mouse |
|--------|-------|
| AI backend menu (startup, F8) | Click highlights a backend, a click on the highlighted one starts it; the "Remember choice" checkbox and Enter / Esc in the footer are clickable |
| Claude start dialog, startup options of the other agents | Options, sections and the footer buttons are clickable |
| Settings (Shift+F8) | Tabs, rows, dropdown entries, "Save & Close" / "Close"; wheel moves the selection |
| File menu (F9) | A click on an entry runs it |
| Fuzzy finder (Ctrl+P) | Click selects, second click opens; wheel moves the selection |
| Setup wizard | Footer buttons, shell list, backend selector, path fields |
| Input dialogs | "Enter: Confirm" / "Esc: Cancel" are buttons; a click in the text places the cursor |
| Confirmations, update dialog | Buttons |

Two rules hold throughout. In a list, the first click selects a row and a click
on the selected row activates it. A click outside closes a dialog only where
closing is harmless: the startup dialogs ignore it, because closing them starts
the agent.

#### Mouse Selection (Click & Drag)
1. Click and drag in Terminal or Preview panes to select text character-by-character
2. Release to automatically copy selection to System Clipboard
3. Selection is constrained to pane boundaries
4. Yellow highlight shows selected characters

**Note:** Mouse selection is character-level (not line-based like keyboard selection).

**Returning from another application:** the click that brings the terminal window
forward only activates it — it moves focus to the pane under the cursor and stops
there. Without this it would reach the application in the pane and, in a Claude
Code dialog, answer the question you had not read yet. The next click works
normally. Scrolling is never affected.

**When the pane runs a mouse-aware application** (Claude Code, lazygit, or anything
else that enables mouse tracking), the mouse belongs to that application — this is
what makes Claude Code's "Jump to bottom (click)" button and lazygit's panels
clickable, and Claude Code marks text itself. In panes without mouse tracking —
a plain shell, the preview pane — nothing changes: click and drag still selects
text in the workbench.

#### Intelligent Filtering
When copying to Claude, output is automatically filtered:
- Shell prompts removed (user@host$, >, >>>, etc.)
- Error messages and stack traces preserved
- Directory listing noise filtered
- Consecutive blank lines collapsed (max 2)
- Syntax auto-detection (Python, Rust, JavaScript, Bash, XML)

### Drag & Drop
- Drag files from File Browser to terminal panes
- Paths with spaces are automatically quoted
- Insert file paths directly into Claude or Terminal

### Git Integration
- Remote check is off by default (a fetch runs the repository's own git config): switch on *Check Git Remote at Startup* for one fetch of the launch directory, or `git.auto_fetch` for a fetch on every repository switch
- Prompts to pull if remote is ahead; F9 → p pulls on demand
- Color-coded file status in file browser

### SSH Image Paste

When you connect via SSH (e.g. from a macOS or Linux workstation to a remote
server) and run ai-workbench remotely, **text paste (`Cmd+V` / `Ctrl+Shift+V`)
works** but **image paste (`Ctrl+V`)** in the Claude pane does **not** — Claude
Code on the remote host can only see the remote clipboard, not the clipboard of
your local machine.

**Built-in route — no helper needed.** An image can travel as text. Paste it
Base64-encoded and ai-workbench decodes it, stores it as a file on the remote
host and hands the pane the file path instead of the Base64 block. This works
in the AI pane and in the Terminal pane, for PNG, JPEG, GIF and WebP.

- **iTerm2:** with an image in the clipboard, `Cmd+V` asks how to paste it.
  Choose **"Paste Base64-encoded content"** (tick "Remember my choice" to make
  it the default).
- **Any other terminal:** put the Base64 text into the clipboard yourself,
  e.g. `base64 -i shot.png | pbcopy` on macOS, then paste as usual.

The file lands in `~/.cache/ai-workbench/pasted-images/` (macOS:
`~/Library/Caches/ai-workbench/pasted-images/`), readable only by you; files
older than seven days are removed when the next image is pasted. The footer
confirms each image with its size and path.

The other choices of iTerm2's dialog do not help on a remote host: "Save to a
temporary file and paste the path" pastes a path on your *local* machine, and
"Upload" copies via scp to the host name the remote shell reports, which often
does not resolve from your workstation.

**Alternative: `cc-clip`** — makes a plain `Ctrl+V` work. ai-workbench integrates with
[`cc-clip`](https://github.com/ShunmeiCho/cc-clip), an external bridge that
forwards images from your local clipboard to the remote host over an SSH
reverse tunnel.

**Setup (one-time):**

```bash
# 1. On your local machine
brew install shunmeicho/tap/cc-clip   # macOS
cargo install cc-clip                 # Linux
cc-clip-daemon &     # or as a LaunchAgent / systemd user unit

# 2. ~/.ssh/config (local side)
Host my-server
    RemoteForward 9998 localhost:9998

# 3. On the remote server
cargo install cc-clip
```

**Verification:**

```bash
ai-workbench --ssh-paste-diag
```

The diagnostic checks (1) SSH session detection, (2) `cc-clip` on `$PATH`,
and (3) reverse-tunnel reachability of port 9998. All three must pass for
`Ctrl+V` image paste via `cc-clip`; the Base64 route needs none of them.

**Behavior in the TUI:**

- The first `Ctrl+V` in the Claude pane during an SSH session triggers a
  one-time yellow footer hint pointing here.
- The wizard (first run) shows an SSH-specific step with detection status
  and setup instructions when started over SSH.
- Settings (Shift+F8) → SSH lets you toggle the feature, override the helper
  path, or reset the dismissed-hint flag.

### Remote Export & Preview (SSH)

When you run ai-workbench on a remote (SSH) host, `o` (browser preview)
and `Ctrl+X` export used to run `xdg-open` **on the server** — with no display
that hijacks and corrupts the TUI's terminal. Now, on an SSH session the file
is instead **streamed to your local terminal**:

- **iTerm2 / WezTerm** (macOS or Linux): the file is transferred via iTerm2's
  OSC 1337 "File Download" escape over the existing SSH connection and lands in
  your local `~/Downloads` (no daemon, no port forwarding). Open it there. Large
  PDFs use the multipart protocol automatically.
- **Terminus/Tabby, plain xterm, Kitty**: no transfer support — the file stays
  on the server and its path is shown in the footer (`💾 Saved on server: …`);
  the TUI is never corrupted.

#### Opening pages in your local browser (page server)

With any SSH client — Termius included — the page can open in the browser on
your own machine. On an SSH session the workbench also serves every page it
would have opened (`o` preview, reader view `Ctrl+B o`, `Ctrl+X` exports) on
`127.0.0.1:8765` **of the server**. Forward that port once per host:

```
ssh -L 8765:127.0.0.1:8765 user@host        # one-off
LocalForward 8765 127.0.0.1:8765             # or in ~/.ssh/config, under Host
```

In Termius: host settings → **Port Forwarding** → **Local**, local port 8765,
destination `127.0.0.1:8765`.

After `o` or a reader export the footer shows the address for 12 seconds, e.g.
`🌐 http://localhost:8765/3f9c…/README.html`, and puts it on the clipboard
(over SSH via OSC 52, if your terminal allows it). Paste it into your local
browser; in iTerm2 a Cmd-click on the address works too. Opening the same file
again keeps the address, so a reload shows the new version. The part before
the page name (`http://localhost:8765/3f9c…/`) lists all pages of this run.

- The server listens on the loopback interface only, and every address carries
  a random token created per run, so other users on the server cannot read the
  pages. It serves only pages the workbench handed over, keeps the last 30 in
  memory and stops with the workbench.
- HTML or SVG files opened as they are (e.g. from a foreign repository) are
  served sandboxed: their scripts do not run.
- If 8765 is taken (a second workbench on the same server), the next free port
  up to 8774 is used — the footer shows which; forward that one too.
- iTerm2/WezTerm still get the file in `~/Downloads` as well.
- Images that a Markdown file links from disk do not show over this route.

**Config** (`~/.config/ai-workbench/config.yaml`, under `ui:`):

```yaml
ui:
  remote_transfer: auto   # auto | off | iterm2 | wezterm
  remote_page_port: 8765  # page server over SSH; 0 = off (Settings → Paths)
  intro_animation: true   # startup "Glitch & Scanline Reveal" intro (set false to skip)
```

`auto` detects the terminal; `off` never transfers (keep on server); force
`iterm2`/`wezterm` when tmux/SSH strips the `TERM_PROGRAM` marker.

`intro_animation` plays a ~4.5 s cyberpunk glitch/scanline reveal of the
"AI WORKBENCH" logo at startup. Press any key or click to skip it; set to
`false` to disable it entirely (e.g. on slow or headless systems).

While the terminal is being probed and the panes spawn, a static boot screen
(wordmark, version, and a status line such as "probing terminal...") appears
immediately — there is no black screen before the intro. The boot screen is
always shown and is independent of `intro_animation`.

**Verification:**

```bash
ai-workbench --open-diag
```

Reports SSH state, the detected terminal capability, the raw environment
markers, the effective export directory, and the configured mode. Note: under
tmux you also need `set -g allow-passthrough on` (tmux ≥ 3.3).

### Pasting Multi-Line Text

Pasting works the same in all three PTY panes, whichever way you trigger it —
your terminal's own paste (`Cmd+V` on macOS, `Ctrl+Shift+V` on Linux), **F11**
Universal Paste, or right-click. The text is delivered as one block whenever the
program running in the pane asks for bracketed paste, which Claude Code,
OpenCode, Pi, Codex, `fish` and `vim` all do. Line breaks in the pasted text stay
line breaks and no longer submit the input early.

If a program does *not* request bracketed paste, the text is sent as plain
keystrokes — its newlines then act as Enter, which is that program's behavior,
not a limitation of the workbench.

### Clipboard Troubleshooting (Debian / Xfce / Kitty / XRDP)

The clipboard uses a fallback chain: `arboard` → `xclip` → `xsel` → `wl-copy` →
OSC 52 (copy) and `arboard` → `xclip -o` → `xsel -b -o` → `wl-paste` (paste). On
Linux without any helper installed, a yellow footer banner warns you at launch.

```bash
sudo apt install xclip xsel xfce4-clipman-plugin
pgrep -af xrdp-chansrv      # must be running (default with xrdp)
# ~/.config/kitty/kitty.conf:
clipboard_control write-clipboard write-primary read-clipboard read-primary no-append
```

With `xclip` installed, the app picks the `SubprocessFirst` strategy automatically
and writes directly into the X11 selection — exactly the path `xrdp-chansrv` syncs
to the RDP channel. Use **F11 Universal Paste** to bypass Kitty's bracketed-paste
bridge when it cannot read the system clipboard under XRDP. Run
`ai-workbench --clipboard-diag` to print the active strategy, helper paths,
relevant environment variables, and a copy/paste roundtrip test. Override the
strategy with `CLAUDE_WORKBENCH_CLIPBOARD=osc52|arboard|subprocess`.

### Agent Status in Terminal Hosts (Herdr)

Hosts such as Herdr show coding agents in a sidebar. An agent tells its
terminal what it is doing through program status reports (OSC 7501), and
Claude Code sends them only when the terminal answers its support query.

At startup the workbench asks the outer terminal whether it supports the
protocol (`program status probe` in `update.log`). If it does, the AI pane
answers the agent's query and forwards its reports to the host, so the agent
appears in the host's list with its state. When the agent exits, is restarted
or replaced via F8, or the workbench quits, its entry is cleared. Only the AI
pane is relayed; on terminals without support nothing changes and no extra
bytes are sent.

### Shortcut Check

A terminal host can bind keys of its own. Such a key never reaches the
workbench, and the shortcut on it silently does nothing — Herdr's defaults, for
example, use `F2` to rename a tab and `Shift+F2` to rename a space.

The check compares the workbench shortcuts with Herdr's key bindings
(`~/.config/herdr-app/keys.json`) and lists:

| Mark | Meaning |
|------|---------|
| ✗ | Herdr runs its own command on this key; the workbench never gets it |
| ! | A Herdr key types a workbench shortcut (`Cmd+Left` sends `Ctrl+A`, which toggles autosave) |
| ✓ | The key is handed to the terminal, so the workbench receives it |

It also says whether the workbench itself assigns a key twice.

Where to find it: the last section of the **F12** help, or from the shell:

```bash
ai-workbench --shortcut-diag    # exit status 1 when a key is taken (✗)
```

To resolve a ✗, hand the key to the terminal in the `terminal` section of
Herdr's keys file. Herdr reloads the file when it changes:

```json
"terminal": {
  "f2": "terminal",
  "shift-f2": "terminal"
}
```

Only Herdr is checked. Shortcuts taken by the operating system or by another
terminal are not visible from here; `ai-workbench --key-diag` shows which keys
a terminal actually delivers. The setup wizard lists Herdr as an optional,
recommended host and shows the number of collisions when it is installed.

### Crash Log

If the app ever misbehaves — a pane stops updating, or the display falls apart —
check the crash log:

```bash
cat ~/Library/Caches/ai-workbench/crash.log     # macOS
cat ~/.cache/ai-workbench/crash.log             # Linux
```

Every internal error is recorded there with thread, source location and
backtrace. A message printed to the terminal would be overpainted by the next
frame, so this file is the one place the evidence survives. When a background
task fails, the footer shows a red `⚠ internal error — see crash.log` — the app
keeps running, but whatever that task did (a pane, the clipboard) has stopped.
Please attach the file when reporting a problem.

---

<a name="deutsch"></a>
## Deutsch

### Tastenkürzel

#### Global (funktionieren überall, auch in Terminals)
| Taste | Aktion |
|-------|--------|
| Ctrl+Q | Beenden (Ctrl+C geht an den Bereich, z. B. zum Abbrechen eines Befehls) |
| Ctrl+P | Fuzzy-Finder |
| Ctrl+O | Markdown-Preview öffnen (Pfad-Dialog mit Tab-Vervollständigung) |
| Ctrl+X | Markdown als MD/PDF exportieren (Formatwahl + Zielpfad) |
| Shift+F2 | In externem Editor öffnen (Vorschau-Datei wenn Vorschau aktiv, sonst Dateibrowser-Auswahl; konfigurierbar in Einstellungen F8) |
| Ctrl+V | Aus Zwischenablage einfügen (in Eingabedialogen) |
| Ctrl+Shift+W | Setup-Assistent |
| F1 | Dateibrowser ein-/ausblenden |
| F2 | Vorschau-Bereich umschalten |
| F3 | Vorschau maximieren/wiederherstellen (Fullscreen-Editor) |
| F4 | Claude Code fokussieren |
| F5 | LazyGit umschalten (startet im aktuellen Verzeichnis neu) |
| F6 | Benutzer-Terminal umschalten (wechselt ins aktuelle Verzeichnis) |
| F7 | Claude Einstellungen (~/.claude) |
| F8 | KI-Backend-Menü öffnen — Claude / Codex / Antigravity / OpenCode / Pi / Ollama-Varianten. F8 oder ↑↓/j k bewegen die Auswahl, Enter öffnet den passenden Startdialog und startet den KI-Bereich neu, Esc bricht ab |
| Leertaste | Nur im Startmenü: *Remember choice* ankreuzen — spätere Starts überspringen das Menü und starten direkt die zuletzt genutzte CLI. Wieder einschalten über Einstellungen → General → *Ask for AI CLI at Startup* |
| Shift+F8 | Einstellungen |
| F9 | Datei-Menü (Dateibrowser) / Letzten Kommando-Block (Terminal) bzw. letzte N Zeilen (Claude, LazyGit) kopieren |
| Shift+F9 | Letzte N Zeilen mit interaktiver Eingabe kopieren (Terminal-Bereiche) |
| Shift+F4 | Leseansicht: Pane-Inhalt als lesbare Seite im Browser öffnen (KI-Pane und Terminal-Pane) |
| Ctrl+F4 | Kopier-Dialog (wie der **Copy**-Knopf oben rechts im Pane-Rahmen): reiner Text in die Zwischenablage (KI-Pane, Vorschau; im Terminal-Pane `Ctrl+B y`) |
| F10 | Über |
| F12 | Hilfe |
| Esc | Dialoge/Hilfe schließen |

In einem Backend-Startdialog wechseln `Tab` / `Shift+Tab` die Sektion, die Pfeiltasten ändern die Auswahl und in Modell- oder Agent-Sektionen kann direkt Text eingegeben werden. `Enter` startet mit den angezeigten Optionen; `Esc` verwendet die konfigurierten Standardwerte. Claudes Startdialog lässt sich unter Einstellungen → General → *Show Claude Start Dialog* abschalten: Claude startet dann sofort mit den zuletzt dort per `Enter` bestätigten Werten für das Projekt, in dem sie gestartet wurde.

#### Einstellungen / Eingabedialoge (bei Bearbeitung eines Textfelds)
| Taste | Aktion |
|-------|--------|
| ← / → | Cursor um ein Zeichen bewegen |
| Home / End | An Zeilenanfang / -ende springen |
| Backspace | Zeichen vor dem Cursor löschen |
| Delete | Zeichen am Cursor löschen |
| Ctrl+V / Cmd+V | Aus Zwischenablage einfügen |
| Ctrl+C / Esc | Bearbeitung abbrechen |
| Enter | Wert bestätigen |
| Alt+Shift+Links | Dateibrowser-Breite verkleinern |
| Alt+Shift+Rechts | Dateibrowser-Breite vergrößern |
| Alt+Shift+Oben | Claude-Bereich verkleinern |
| Alt+Shift+Unten | Claude-Bereich vergrößern |

#### Bereich-Größenänderung (Maus)
Ziehen Sie Bereichsgrenzen zum interaktiven Ändern der Größe. Änderungen werden automatisch gespeichert.

#### Kontext-spezifisch (nur FileBrowser/Preview)
| Taste | Aktion |
|-------|--------|
| ? | Hilfe (nicht in Terminals) |

#### Dateibrowser
| Taste | Aktion |
|-------|--------|
| j/k, Up/Down | Navigieren |
| Bild↑/Bild↓ | Eine Seite weiter |
| Pos1/Ende, g/G | Erster / letzter Eintrag |
| Enter, Rechts, l | Ordner: auf-/zuklappen. Datei: Fokus in die Vorschau |
| Backspace, Links, h | Ordner zuklappen oder zum übergeordneten Ordner springen |
| L | Markierten Ordner zur Wurzel des Baums machen |
| H | Wurzel des Baums eine Ebene nach oben |
| Klick auf ▶/▼ oder Ordnersymbol | Ordner auf-/zuklappen |
| Doppelklick | Ordner auf-/zuklappen (`file_browser.double_click_ms`, Standard 300) |
| . | Versteckte Dateien umschalten |
| o | Im Browser öffnen |
| O | Markierten Ordner im Finder öffnen (ein Ordner mit Endung, z. B. `.app`, wird dort nur gezeigt, nicht gestartet) |
| F9 → g | Zu Pfad springen |

Neue Dateien und Ordner (F9 → n / N) entstehen im markierten Ordner bzw. neben
der markierten Datei.

#### Remote-Prüfung beim Start
Ist **Einstellungen (F8) → General → Check Git Remote at Startup** eingeschaltet
(`git.check_on_startup: true`), holt die Workbench einmal pro Start den Stand des
Repositories ab, in dem sie gestartet wurde, und bietet einen Pull an, wenn der
Branch zurückliegt. Standardmäßig aus, weil ein Fetch die Git-Konfiguration
dieses Repositories ausführt. Beim Navigieren in andere Repositories wird nie
gefetcht, solange `git.auto_fetch` nicht gesetzt ist.

#### Vorschau-Bereich (Nur-Lesen)
| Taste | Aktion |
|-------|--------|
| j/k, Up/Down | 1 Zeile scrollen |
| PageUp/Down | 10 Zeilen scrollen |
| Home/End | An Anfang/Ende springen |
| h/l | Horizontal scrollen (links/rechts) |
| Shift+Scroll | Horizontales Scrollen mit Mausrad |
| E | Bearbeitungsmodus starten |
| Ctrl+S | Auswahlmodus starten |

#### Suchen & Ersetzen
| Taste | Aktion |
|-------|--------|
| / oder Ctrl+F | Suche starten |
| Ctrl+H | Suchen & Ersetzen (Bearbeitungsmodus) |
| Tab | Such-/Ersetzungsfeld wechseln |
| Ctrl+N / Ctrl+P | Treffer navigieren |
| Ctrl+I | Groß-/Kleinschreibung umschalten |
| Enter | Bestätigen / Aktuellen ersetzen |
| Ctrl+R | Alle Treffer ersetzen |
| Esc | Suche schließen |

#### Editor (Bearbeitungsmodus)
| Taste | Aktion |
|-------|--------|
| Ctrl+S | Speichern |
| Ctrl+A | Autosave ein-/ausschalten |
| Ctrl+Z | Rückgängig |
| Ctrl+C / Cmd+C | Auswahl in Zwischenablage kopieren |
| Ctrl+X / Cmd+X | Auswahl in Zwischenablage ausschneiden |
| Ctrl+V / Cmd+V | Aus Zwischenablage einfügen |
| Ctrl+Y | Aktuelle Zeile löschen |
| Esc | Beenden (Autosave wenn aktiviert, sonst Bestätigung) |

**Autosave-Verhalten:**
- Bei aktiviertem Autosave werden Änderungen automatisch gespeichert bei: Esc (Editor verlassen), Dateiwechsel, Verzeichniswechsel
- Preview-Titel zeigt `[AUTO]` Tag wenn Autosave im Edit-Modus aktiv ist
- Footer-Button zeigt `Auto:ON` / `Auto:OFF` für den aktuellen Status
- Footer rechts zeigt permanent `AUTO:ON` (grün) oder `AUTO:OFF` (gedimmt)
- Nach Autosave-Auslösung zeigt Footer kurz `✓ SAVED` (grüner Flash, 2s)
- Umschaltbar via Ctrl+A im Edit-Modus oder Shift+F8 Einstellungen

**Block-Auswahl & MC Edit Legacy:**
| Taste | Aktion |
|-------|--------|
| Shift+Pfeiltaste | Text auswählen |
| Ctrl+F3 | Block-Markierung umschalten |
| Ctrl+F5 | Block kopieren (Legacy) |
| Ctrl+F6 | Block verschieben (Legacy) |
| Ctrl+F8 | Block löschen |

**Horizontales Scrollen:** `h`/`l` Tasten oder `Shift+Scroll` für horizontales Scrollen im Bearbeitungsmodus.

**Maus:** Vertikale und horizontale Scrollbars per Klick/Drag bedienbar.

#### Terminal-Bereiche
| Taste | Aktion |
|-------|--------|
| Shift+Enter | Zeilenumbruch im KI-Bereich (F4) — benötigt Kitty-Keyboard-Protokoll im Terminal (iTerm2 3.5+, Kitty, WezTerm, Ghostty, Alacritty ≥0.13). Funktioniert seit v1.7.1 auch, wenn ein iTerm2-Keybinding aus Claude Codes `/terminal-setup` die Taste abfängt (sendet nacktes LF, das der KI-Bereich als Zeilenumbruch abbildet). Diagnose: `ai-workbench --key-diag` |
| Alt+Enter | Zeilenumbruch im KI-Bereich (F4) |
| Ctrl+J | Zeilenumbruch im KI-Bereich (F4) |
| \\ + Enter | Zeilenumbruch im Claude Code (F4) — universeller Fallback für Terminals ohne Shift+Enter-Unterstützung (z. B. Terminal.app) |
| Ctrl+S | Auswahl starten |
| F9 | Letzten Kommando-Block (Terminal, voller Scrollback) bzw. letzte N sichtbare Zeilen (Claude/LazyGit, N = `pty.copy_lines_count`, Standard 50) kopieren |
| Shift+F9 | Letzte N Zeilen mit interaktiver Eingabe kopieren |
| Shift+PgUp/PgDn | 10 Zeilen scrollen |
| Shift+Up/Down | 1 Zeile scrollen |
| Alt+Links/Rechts | Wort-Navigation |
| PageUp | An Zeilenanfang springen (Home) |
| PageDown | An Zeilenende springen (End) |

**Mausrad-Scrollen:** Hat die innere Anwendung Mouse-Tracking aktiviert (Claude Code Fullscreen-Renderer, LazyGit), werden Wheel-Events an die Anwendung weitergeleitet, die dann selbst scrollt. Im Alternate Screen ohne Mouse-Tracking (z. B. `less`, `vim`) werden stattdessen Pfeiltasten gesendet. Andernfalls (normale Shell) scrollt das Mausrad wie bisher den lokalen Scrollback-Puffer. `Shift+PgUp/PgDn` scrollt immer den lokalen Scrollback.

#### Copy-Knopf (Ctrl+F4, Ctrl+B y)

KI-Pane, Terminal und Vorschau haben rechts in ihrem oberen Rahmen einen
**Copy**-Knopf. Ein Klick (oder `Ctrl+F4`; im Terminal-Pane `Ctrl+B y`, weil
dessen Tasten an die Shell gehen) öffnet einen Dialog, der **reinen Text** in
die Zwischenablage legt — ohne Formatierung, ohne Zeitstempel. Das ist ein
eigener Weg: Die Leseansicht (Shift+F4) bleibt unverändert.

- **KI-Pane und Terminal:** dieselbe Liste wie in der Leseansicht — alles oder
  gewählte Turns/Befehle, gruppiert, mit Zeitfilter. Im Terminal werden die
  Befehlsblöcke so kopiert, wie sie im Pane standen. Im KI-Pane wählt die
  Zeile **Copy**, was hineinkommt (`c` schaltet weiter, die Optionen sind
  klickbar):
  - **Code** (Standard) — die Code-Blöcke aus den Antworten des Agenten und
    der Code seiner Werkzeugaufrufe (Shell-Befehle, Skripte, geschriebene
    Dateien, Ersetzungen bei Edits), in der Reihenfolge der Sitzung, jeweils
    als Markdown-Codeblock mit Sprache. Ein Werkzeugaufruf bekommt eine
    Beschriftung mit Werkzeug und Zweck, z. B. `**Bash** · Run the tests`.
    Fehlgeschlagene, abgelehnte und unterbrochene Aufrufe bleiben draußen.
  - **Answers** — die abschließende Antwort jedes Turns als Markdown, ohne
    Prompts, Werkzeugaufrufe und die kurzen Zwischennotizen des Agenten. Der
    Modus zum Weitergeben einer Antwort.
  - **Everything** — Prompts mit `> ` zitiert, Antworten als
    Markdown-Quelltext und Werkzeugaufrufe als je eine Zeile.

  Bei mehr als einem Turn setzen *Code* und *Answers* über jeden Turn eine
  Überschrift `## Datum Uhrzeit · Prompt`.
- **Vorschau:** *Marked selection* (wenn ein Block markiert ist, dann
  vorgewählt; ohne Markierung bietet *Last mouse selection* an, was zuletzt
  mit der Maus in dieser Datei ausgewählt wurde — bis die Datei verlassen
  oder neu geladen wird oder der Dialog etwas kopiert hat),
  *Visible lines*, *Whole file* oder *Lines* von–bis. Ziffern
  füllen die Zeilenfelder, `Tab` oder `←`/`→` wechselt zwischen ihnen. In
  einer gerenderten Markdown-Vorschau zählen die Zeilennummern die
  gerenderten Zeilen; *Whole file* kopiert den Markdown-Quelltext.
- `Enter` kopiert, `Esc` bricht ab; Zeilen, Felder und Fußzeile sind
  anklickbar. Der Footer bestätigt, was kopiert wurde — im KI-Pane, woher der
  Code stammt, z. B. *Copied 10 blocks from tool calls — the answers have no
  code blocks (c: Answers)*, sonst die Zahl der Zeilen.

#### Leseansicht (Shift+F4, Ctrl+B o)

Terminal-Ausgaben und Antworten des Agenten sind in einem schmalen Pane
mühsam zu lesen. Die Leseansicht öffnet den Inhalt des fokussierten Panes als
formatierte Seite im Browser — so wie `o` eine Datei als Vorschau öffnet.

- **KI-Pane (Claude Code):** Die Seite entsteht aus dem Sitzungsprotokoll, das
  Claude Code selbst schreibt. Antworten erscheinen deshalb als gerendertes
  Markdown mit Überschriften, Tabellen und Codeblöcken. Werkzeugaufrufe sind
  auf je eine Zeile eingeklappt und lassen sich einzeln oder alle auf einmal
  aufklappen.
- **Terminal-Pane:** Der Verlauf (so tief wie `pty.scrollback_lines`,
  Standard 1000; Einstellungen → General) wird an jedem
  Shell-Prompt in Blöcke aus Befehl und Ausgabe zerlegt.
- **Copy-Schaltflächen:** Jeder Codeblock und jeder Ausgabeblock hat eine. Bei
  einer Befehlszeile kopiert sie den Befehl ohne Prompt-Zeichen; bei einer
  Antwort des Agenten kopiert **Copy Markdown** den Markdown-Quelltext.
- **Was exportiert wird:** Ein Auswahldialog listet den Inhalt in Gruppen.
  **Export everything** ist vorausgewählt, ein einfaches Enter exportiert
  also das ganze Pane. **Export selection** nimmt nur, was angehakt ist:
  - KI-Pane: ein Eintrag je Wechsel (eine eigene Nachricht samt allem, was der
    Agent darauf geantwortet hat), mit Uhrzeit und der ersten Zeile des
    Prompts. Gruppiert wird nach Arbeitsverzeichnis und Git-Branch; eine
    Komprimierung der Sitzung beginnt eine neue Gruppe.
  - Terminal-Pane: ein Eintrag je Befehl, gruppiert nach dem
    Arbeitsverzeichnis der Shell bei der Eingabe.
  - Tasten: ↑↓ bewegen, Leertaste hakt die Zeile an (eine Gruppe hakt alle
    ihre Einträge an), `a` / `n` alle / keine, ←→ klappt eine Gruppe ein und
    aus, `t` wechselt den Zeitfilter **All / Last hour / Today**, Enter
    exportiert, Esc bricht ab. Alles ist anklickbar; das Mausrad bewegt die
    Markierung.
  - Der Zeitfilter gilt für beide Varianten. Einträge ohne bekannte Uhrzeit
    kommen nur bei **All** mit.
- **Zeitstempel:** Jede Nachricht (KI-Pane) und jeder Befehl (Terminal-Pane)
  zeigt, wann sie geschrieben bzw. eingegeben wurde. Der Terminalpuffer kennt
  keine Zeiten: Das Pane notiert sie ab seinem Start, ältere Befehle und
  solche, die über mehrere Zeilen umbrechen, haben keine.
- **Gruppenüberschriften:** Hat der Inhalt mehr als eine Gruppe, wiederholt
  die Seite die Gruppennamen als Überschriften.
- **Schriftgröße und Theme:** Die Zeile **Look** im Auswahldialog stellt das
  Theme (`auto`, `light`, `dark`, `sepia`; `auto` folgt dem System) und die
  Schriftgröße ein — `v` wechselt das Theme, `+` / `-` ändern die Größe um
  ein Pixel (10–32 px), die Optionen sind anklickbar. Die Wahl wird sofort
  gespeichert und gilt für jede Browserseite der Workbench: die Leseansicht
  und die `o`-Vorschau von Markdown- und Quelltextdateien. Dieselben Werte
  stehen in Einstellungen → Document (**Browser Page Font Size**, Standard
  `17px`, und **Browser Page Theme**), in der `config.yaml` als
  `document.reader.font_size` und `document.reader.theme`. Auf der Seite
  ändern **A−** / **A+** und die Theme-Liste beides nur für die geöffnete
  Ansicht.
- **`o`-Vorschau:** Mit `o` geöffnete Markdown- und Quelltextdateien nutzen
  dieselbe Seite: Theme, Schriftgröße, Ränder, Werkzeugleiste und
  Copy-Schaltflächen. Quelltext wird passend zum jeweiligen Theme eingefärbt.
- Auch die eigenen Nachrichten werden als Markdown dargestellt; ihre
  Zeilenumbrüche bleiben wie getippt.

Im Terminal-Pane gehen Tasten an die Shell, das Kürzel lautet dort
`Ctrl+B o`; `Shift+F4` gilt im KI-Pane (und im Terminal-Pane, wenn die
Prefix-Taste abgeschaltet ist).

Grenzen: Für andere Agenten (OpenCode, Pi, Codex, Antigravity) gibt es noch
keinen Protokoll-Leser — bei ihnen und bei Vollbildprogrammen im Terminal-Pane
zeigt die Seite den Text, der gerade auf dem Bildschirm des Panes steht. Ist
das konfigurierte Claude-Kommando ein Wrapper-Skript, wird die jüngste Sitzung
des Projekts genommen, und die Seite weist darauf hin.

Die Seite enthält alles, was im Pane stand, auch Vertrauliches, das dort
ausgegeben wurde. Lokal ist sie eine temporäre Datei, die beim Beenden der
Workbench gelöscht wird. Über SSH ohne Dateiübertragung bleibt eine Kopie als
`<Export-Verzeichnis>/.preview/terminal.html` bzw. `agent.html` liegen (wird
jedes Mal überschrieben, nicht gelöscht) — bei sensiblem Inhalt selbst entfernen.

#### Benutzer-Terminal Prefix-Taste (F6, Ctrl+B)

Im **Benutzer-Terminal-Bereich (F6)** gehen alle Tasten — inklusive **F1–F12** und **Ctrl+X / Ctrl+S / Ctrl+O / Ctrl+P / Ctrl+E** — direkt an das laufende Programm, sodass Vollbild-TUIs wie **nano**, **mc** (Midnight Commander) und **vim** korrekt funktionieren. Workbench-Befehle erreicht man über eine tmux-artige Prefix-Taste:

| Taste | Aktion |
|-------|--------|
| Ctrl+B 1 / 2 / 3 | Dateibrowser / Vorschau / Vorschau maximieren umschalten |
| Ctrl+B 4 / 5 / 6 | Claude fokussieren / LazyGit / Terminal umschalten |
| Ctrl+B ? (oder h) | Hilfe |
| Ctrl+B s | Terminal-Auswahl starten |
| Ctrl+B c | Letzte Kommando-Ausgabe kopieren |
| Ctrl+B o | Leseansicht des Terminal-Inhalts im Browser |
| Ctrl+B y | Kopier-Dialog (wie der Copy-Knopf) |
| Ctrl+B Ctrl+B | Ein literales Ctrl+B an das Terminal senden |
| Ctrl+Q | Workbench beenden (immer reserviert, wird nie durchgereicht) |

Solange der Prefix „scharf" ist, zeigt die Fußzeile die verfügbaren Befehle. Dies betrifft nur das **Benutzer-Terminal** — die Bereiche **Claude** und **LazyGit** behalten die gewohnten Shortcuts. Mit `pty.terminal_prefix: ""` (oder `"none"`) in der `config.yaml` lässt sich das Durchreichen abschalten und das alte Verhalten wiederherstellen; Standard ist `"ctrl+b"`.

#### Auswahlmodus (Ctrl+S in Terminal/Vorschau)
| Taste | Aktion |
|-------|--------|
| j/k, Up/Down | Auswahl anpassen |
| Shift+Up/Down | Um 5 Zeilen anpassen |
| g / G | An Buffer-Anfang/-Ende springen |
| Enter / y | An Claude kopieren |
| Ctrl+C | Ins System-Clipboard kopieren |
| Esc | Abbrechen |

#### F9 Ausgabe kopieren (Terminal-Bereiche)

**F9** drücken, um Terminal-Ausgabe direkt in die Zwischenablage zu kopieren. Im Footer erscheint 2 Sekunden lang ein grüner **„✓ N Zeilen"**-Flash.

- **Terminal-Bereich (F6):** kopiert den **ganzen letzten Kommando-Block** — vom letzten Shell-Prompt bis zum Ende — aus dem *vollen Scrollback*, sodass auch ältere, weggescrollte Zeilen enthalten sind. Wird keine Prompt-Grenze erkannt, greift ein Fallback auf die letzten N Zeilen des vollen Puffers.
- **Claude Code (F4) / LazyGit (F5):** kopiert die letzten **N sichtbaren Zeilen** (diese Bereiche sind TUI-Apps ohne regulären Scrollback).

Fallback-/Sichtbar-Zeilenanzahl in `config.yaml` konfigurieren:
```yaml
pty:
  copy_lines_count: 50  # Standard: 50. Für längere Ausgaben erhöhen (z.B. 100, 200)
```

Mit **Shift+F9** öffnet sich ein Eingabedialog, in dem eine eigene Zeilenanzahl eingegeben werden kann. Der Dialog ist mit dem konfigurierten Standardwert vorausgefüllt.

**Hinweis:** F9 im Dateibrowser öffnet weiterhin das Datei-Menü — die Taste ist kontextsensitiv.

#### Dialog-Eingabefelder
| Taste | Aktion |
|-------|--------|
| Links/Rechts | Cursor bewegen |
| Home/End | An Anfang/Ende springen |
| Backspace | Vor Cursor löschen |
| Delete | An Cursor löschen |
| Enter | Bestätigen |
| Esc | Abbrechen |

### Claude Vollbildmodus

Wenn alle oberen Bereiche (Dateibrowser, Vorschau, LazyGit, Terminal) ausgeblendet sind, nutzt Claude Code automatisch den gesamten Bildschirm. Bereiche mit F1, F2, F5, F6 ein-/ausblenden um den Vollbildmodus zu aktivieren/deaktivieren.

### Claude Startup-Dialog

Beim Start erscheint ein Dialog zur Vorkonfiguration von Claude Code mit drei Sektionen: **Permission Mode** (6 Modi inkl. `auto`), **Model** (Fable/Opus/Sonnet/Haiku) und **Effort** (low…max). Alles lässt sich mit Tastatur oder Maus bedienen.

| Eingabe | Aktion |
|---------|--------|
| Tab / Shift+Tab | Zwischen Sektionen wechseln |
| ↑/↓ oder k/j | Items in Permission-Liste navigieren |
| ←/→ oder ↑/↓ | Radio-Option in Model/Effort wählen |
| Klick auf eine Option | Option auswählen |
| Doppelklick auf einen Permission Mode | Auswählen und starten |
| Enter / Klick auf **Starten** | Starten und Auswahl für dieses Projekt merken |
| Esc / Klick auf **Gemerkte Werte** | Mit den gemerkten Werten starten, nichts speichern |

Ein Klick außerhalb des Dialogs bewirkt nichts.

Die Auswahl wird **pro Projekt** gemerkt — das Git-Repository, in dem die Workbench gestartet wurde (das nächste übergeordnete Verzeichnis mit `.git`), sonst das Startverzeichnis. Gespeichert wird sie in `~/.config/ai-workbench/session.yaml` unter `projects`, nie im Projekt selbst. Ein Projekt, das zum ersten Mal geöffnet wird, startet mit der zuletzt irgendwo getroffenen Auswahl; diese steht zusätzlich in `config.yaml` unter `claude.*` (`default_permission_mode`, `default_model`, `default_effort`).

Session-Name und Worktree gehören seit v1.18.0 nicht mehr zum Dialog; `default_session_name` und `default_worktree` in `config.yaml` werden ignoriert. Wer Claude mit `--name` oder `--worktree` starten will, ergänzt das Flag in `pty.claude_command`.

**Permission Modes (6):** `default`, `acceptEdits`, `auto`, `plan`, `bypassPermissions`, `dangerouslySkip`. Der neue `auto`-Modus laesst Claude jeden Tool-Call auf riskante Aktionen und Prompt-Injection pruefen — ideal fuer Long-Running Tasks.

**Model:** Die Optionen `Fable`/`Opus`/`Sonnet`/`Haiku` bilden die CLI-`--model`-Aliase ab, die immer auf die neueste Version der jeweiligen Stufe zeigen (keine feste Versionsnummer). `CLI-Default` übergibt kein `--model`-Flag.

**Tägliches Claude-Update:** Beim ersten Start pro Tag führt ai-workbench `claude update` als detachten Hintergrundprozess aus (transparent — Ausgabe geht ins Update-Log, nicht ins TUI), damit die Claude-CLI aktuell bleibt. Pro Tag in `session.yaml` (`last_claude_update`) vermerkt; abschaltbar via `claude.daily_update: false`.

### Dateibrowser-Funktionen

#### Git-Status-Integration
Farbcodierte Indikatoren zeigen den Dateistatus:
- **Gelb (?)**: Ungetrackt
- **Orange (M)**: Modifiziert
- **Grün (+)**: Staged
- **Grau (·)**: Ignoriert
- **Rot (!)**: Konflikt

Die Statusleiste zeigt Dateigröße, Änderungsdatum und Git-Branch-Info.

#### Datei-Menü (F9)
| Taste | Aktion |
|-------|--------|
| n | Neue Datei |
| N | Neues Verzeichnis |
| r | Umbenennen |
| u | Duplizieren |
| c | Kopieren nach... |
| m | Verschieben nach... |
| d | Löschen |
| x | Markdown/PDF exportieren (Formatwahl für Markdown-Dateien) |
| y | Absoluten Pfad kopieren |
| Y | Relativen Pfad kopieren |
| g | Zu Pfad springen |
| i | Zur .gitignore hinzufügen |
| p | Git Pull (mit Rückfrage; unabhängig von `git.auto_fetch`) |

### Browser-Vorschau (o-Taste)
Dateien in externen Anwendungen öffnen:
- **HTML/HTM**: Direkte Browser-Öffnung
- **Markdown**: Öffnet als Leseseite — Theme und Schriftgröße aus Einstellungen → Document
- **PDF**: Öffnet im Standard-PDF-Viewer
- **Bilder**: PNG, JPG, GIF, SVG, WebP im System-Viewer
- **Code-Dateien**: 500+ Sprachen mit Syntax-Highlighting (Rust, Python, JS, Go, etc.)
- **Config-Dateien**: TOML, INI, CONF, CFG, ENV, YAML, JSON, XML, Properties u.v.m.
- **Text-Dateien**: LOG, CSV, TSV und andere Textdateien
- **O (Shift+O)**: Verzeichnis im Finder/Dateimanager öffnen

### Terminal-Auswahlmodus

#### Tastatur-Auswahl (Ctrl+S)
1. Ctrl+S in einem Terminal-Bereich drücken
2. j/k oder Pfeiltasten zur Anpassung der Auswahl
3. Shift+Up/Down für 5-Zeilen-Sprünge
4. g/G zum Springen an Anfang/Ende des Buffers
5. Enter oder y zum Kopieren an Claude, Ctrl+C ins System-Clipboard
6. Esc zum Abbrechen

#### Dialoge und Menüs (Maus)

Jeder Dialog lässt sich neben der Tastatur auch mit der Maus bedienen.

| Dialog | Maus |
|--------|------|
| AI-Backend-Menü (Start, F8) | Klick markiert ein Backend, ein Klick auf das markierte startet es; das Kästchen „Remember choice“ sowie Enter / Esc in der Fußzeile sind anklickbar |
| Claude-Startdialog, Startoptionen der anderen Agenten | Optionen, Sektionen und die Schaltflächen der Fußzeile sind anklickbar |
| Einstellungen (Shift+F8) | Reiter, Zeilen, Einträge der Auswahlliste, „Save & Close“ / „Close“; das Mausrad bewegt die Auswahl |
| Dateimenü (F9) | Ein Klick auf einen Eintrag führt ihn aus |
| Fuzzy-Finder (Ctrl+P) | Klick wählt aus, zweiter Klick öffnet; das Mausrad bewegt die Auswahl |
| Einrichtungsassistent | Schaltflächen der Fußzeile, Shell-Liste, Backend-Auswahl, Pfadfelder |
| Eingabedialoge | „Enter: Confirm“ / „Esc: Cancel“ sind Schaltflächen; ein Klick in den Text setzt den Cursor |
| Bestätigungen, Update-Dialog | Schaltflächen |

Zwei Regeln gelten durchgehend. In einer Liste wählt der erste Klick eine Zeile
aus, ein Klick auf die ausgewählte Zeile löst sie aus. Ein Klick neben den
Dialog schließt ihn nur dort, wo das folgenlos ist: Die Startdialoge ignorieren
ihn, weil ihr Schließen den Agenten startet.

#### Maus-Auswahl (Klicken & Ziehen)
1. In Terminal- oder Vorschau-Bereichen klicken und ziehen für zeichenweise Auswahl
2. Loslassen kopiert automatisch ins System-Clipboard
3. Auswahl ist auf Bereichsgrenzen beschränkt
4. Gelbe Hervorhebung zeigt ausgewählte Zeichen

**Hinweis:** Maus-Auswahl ist zeichenweise (nicht zeilenbasiert wie Tastatur-Auswahl).

**Rückkehr aus einer anderen Anwendung:** Der Klick, der das Terminalfenster nach
vorn holt, aktiviert es nur — er setzt den Fokus auf den Bereich unter dem Zeiger
und endet dort. Andernfalls erreichte er die Anwendung im Bereich und beantwortete
in einem Claude-Code-Dialog die Frage, die du noch gar nicht gelesen hast. Der
nächste Klick wirkt normal. Das Scrollen ist nie betroffen.

**Wenn im Bereich eine maus-fähige Anwendung läuft** (Claude Code, lazygit oder jede
andere Anwendung mit aktivem Mouse-Tracking), gehört die Maus dieser Anwendung —
genau dadurch funktionieren Claude Codes Schaltfläche „Jump to bottom (click)“ und
die Panels von lazygit; Claude Code markiert Text selbst. In Bereichen ohne
Mouse-Tracking — reine Shell, Vorschau-Bereich — ändert sich nichts: Klicken und
Ziehen markiert dort weiterhin Text in der Workbench.

#### Intelligentes Filtering
Beim Kopieren zu Claude wird die Ausgabe automatisch gefiltert:
- Shell-Prompts entfernt (user@host$, >, >>>, etc.)
- Fehlermeldungen und Stack-Traces bleiben erhalten
- Verzeichnislisten-Rauschen gefiltert
- Aufeinanderfolgende Leerzeilen komprimiert (max 2)
- Syntax-Erkennung (Python, Rust, JavaScript, Bash, XML)

### Drag & Drop
- Dateien aus dem Dateibrowser in Terminal-Bereiche ziehen
- Pfade mit Leerzeichen werden automatisch quotiert
- Dateipfade direkt in Claude oder Terminal einfügen

### Git-Integration
- Remote-Prüfung ist standardmäßig aus (ein Fetch führt die Git-Konfiguration des Repositorys aus): *Check Git Remote at Startup* einschalten für einen Fetch des Startverzeichnisses, oder `git.auto_fetch` für einen Fetch bei jedem Repository-Wechsel
- Aufforderung zum Pullen wenn Remote voraus ist; F9 → p holt auf Wunsch
- Farbcodierte Dateistatus im Dateibrowser

### Bild-Paste über SSH

Wenn Du Dich via SSH verbindest (z. B. von einer macOS- oder Linux-Workstation
auf einen Server) und ai-workbench dort startest, funktioniert **Text-Paste
(`Cmd+V` / `Ctrl+Shift+V`)** problemlos, aber **Bild-Paste (`Ctrl+V`)** im
Claude-Pane **nicht** — Claude Code auf dem Server liest nur die Zwischenablage
des Servers, nicht die Deines lokalen Rechners.

**Eingebauter Weg — ohne Hilfsprogramm.** Ein Bild kann als Text reisen. Füge
es Base64-codiert ein: ai-workbench decodiert es, legt es als Datei auf dem
Server ab und übergibt dem Pane den Dateipfad statt des Base64-Blocks. Das
funktioniert im KI-Pane und im Terminal-Pane, für PNG, JPEG, GIF und WebP.

- **iTerm2:** Liegt ein Bild in der Zwischenablage, fragt `Cmd+V`, wie es
  eingefügt werden soll. Wähle **„Base64-codierten Inhalt einfügen“** (mit
  „Meine Auswahl merken“ wird das zum Standard).
- **Jedes andere Terminal:** Lege den Base64-Text selbst in die Zwischenablage,
  unter macOS z. B. mit `base64 -i shot.png | pbcopy`, und füge wie gewohnt ein.

Die Datei liegt in `~/.cache/ai-workbench/pasted-images/` (macOS:
`~/Library/Caches/ai-workbench/pasted-images/`) und ist nur für Dich lesbar;
Dateien, die älter als sieben Tage sind, werden beim nächsten eingefügten Bild
entfernt. Die Fußzeile bestätigt jedes Bild mit Größe und Pfad.

Die übrigen Angebote des iTerm2-Dialogs helfen auf einem Server nicht: „In
temporärer Datei speichern und Pfad einfügen“ fügt einen Pfad auf Deinem
*lokalen* Rechner ein, und „Hochladen“ kopiert per scp an den Hostnamen, den
die entfernte Shell meldet — der ist von der Workstation aus oft nicht
auflösbar.

**Alternative: `cc-clip`** — damit funktioniert ein einfaches `Ctrl+V`.
ai-workbench integriert mit
[`cc-clip`](https://github.com/ShunmeiCho/cc-clip), einer externen Bridge
die Bilder von der lokalen Zwischenablage über einen SSH-Reverse-Tunnel zum
Server überträgt.

**Einmaliges Setup:**

```bash
# 1. Auf dem lokalen Rechner
brew install shunmeicho/tap/cc-clip   # macOS
cargo install cc-clip                 # Linux
cc-clip-daemon &     # oder als LaunchAgent / systemd-User-Unit

# 2. ~/.ssh/config (lokale Seite)
Host mein-server
    RemoteForward 9998 localhost:9998

# 3. Auf dem Server
cargo install cc-clip
```

**Verifikation:**

```bash
ai-workbench --ssh-paste-diag
```

Die Diagnose prüft (1) SSH-Session-Erkennung, (2) `cc-clip` auf `$PATH`
und (3) Reverse-Tunnel-Erreichbarkeit von Port 9998. Alle drei müssen
grün sein, damit Bild-Paste per `Ctrl+V` über `cc-clip` funktioniert; der
Base64-Weg braucht keines davon.

**Verhalten im TUI:**

- Beim ersten `Ctrl+V` im Claude-Pane während einer SSH-Session erscheint
  ein einmaliger gelber Footer-Hinweis mit Verweis auf diese Doku.
- Der Setup-Wizard (Erststart) zeigt einen SSH-spezifischen Schritt mit
  Detection-Status und Setup-Anleitung, sofern er über SSH läuft.
- Einstellungen (Shift+F8) → SSH erlauben das Feature zu deaktivieren, den
  Helper-Pfad zu überschreiben oder den Hinweis-Status zurückzusetzen.

### Remote-Export & -Vorschau (SSH)

Läuft ai-workbench auf einem Remote-Server (SSH), riefen `o` (Browser-
Vorschau) und der `Ctrl+X`-Export bisher `xdg-open` **auf dem Server** auf —
ohne Display kapert das die TUI-TTY und zerschießt den Bildschirm. Jetzt wird
die Datei bei einer SSH-Session stattdessen **an dein lokales Terminal
übertragen**:

- **iTerm2 / WezTerm** (macOS oder Linux): Die Datei wird über die
  iTerm2-OSC-1337-„File Download"-Escape-Sequenz über die bestehende
  SSH-Verbindung übertragen und landet lokal in `~/Downloads` (kein Daemon,
  kein Port-Forwarding). Dort öffnen. Große PDFs nutzen automatisch das
  Multipart-Protokoll.
- **Terminus/Tabby, reines xterm, Kitty**: Kein Transfer-Support — die Datei
  bleibt auf dem Server, der Pfad wird im Footer angezeigt (`💾 Saved on
  server: …`); die TUI wird nie zerschossen.

#### Seiten im lokalen Browser öffnen (Seiten-Server)

Mit jedem SSH-Client – auch mit Termius – lässt sich die Seite im Browser
auf dem eigenen Rechner öffnen. In einer SSH-Sitzung stellt die Workbench
jede Seite, die sie öffnen würde (Vorschau mit `o`, Leseansicht `Ctrl+B o`,
Export mit `Ctrl+X`), zusätzlich auf `127.0.0.1:8765` **des Servers**
bereit. Diesen Port leitest Du einmal pro Host weiter:

```
ssh -L 8765:127.0.0.1:8765 user@host        # einmalig
LocalForward 8765 127.0.0.1:8765             # oder in ~/.ssh/config unter Host
```

In Termius: Host-Einstellungen → **Port Forwarding** → **Local**, lokaler
Port 8765, Ziel `127.0.0.1:8765`.

Nach `o` oder einem Export aus der Leseansicht zeigt die Fußzeile 12 Sekunden
lang die Adresse, etwa `🌐 http://localhost:8765/3f9c…/README.html`, und legt
sie in die Zwischenablage (über SSH per OSC 52, sofern das Terminal es
erlaubt). Im lokalen Browser einfügen; in iTerm2 genügt auch ein Cmd-Klick
auf die Adresse. Wird dieselbe Datei erneut geöffnet, bleibt die Adresse
gleich – ein Neuladen zeigt dann den neuen Stand. Der Teil vor dem Seitennamen
(`http://localhost:8765/3f9c…/`) listet alle Seiten dieses Laufs.

- Der Server lauscht nur auf der Loopback-Schnittstelle, und jede Adresse
  enthält ein zufälliges Kennwort, das bei jedem Start neu entsteht – andere
  Nutzer auf dem Server können die Seiten also nicht abrufen. Er liefert nur
  Seiten aus, die die Workbench übergeben hat, behält die letzten 30 im
  Speicher und endet mit der Workbench.
- HTML- oder SVG-Dateien, die unverändert geöffnet werden (etwa aus einem
  fremden Repository), liefert der Server abgeschottet aus: Ihre Skripte
  laufen nicht.
- Ist 8765 belegt (zweite Workbench auf demselben Server), nimmt sie den
  nächsten freien Port bis 8774 – die Fußzeile zeigt, welchen; den dann
  ebenfalls weiterleiten.
- iTerm2/WezTerm bekommen die Datei weiterhin zusätzlich in `~/Downloads`.
- Bilder, die eine Markdown-Datei von der Festplatte einbindet, erscheinen auf
  diesem Weg nicht.

**Konfiguration** (`~/.config/ai-workbench/config.yaml`, unter `ui:`):

```yaml
ui:
  remote_transfer: auto   # auto | off | iterm2 | wezterm
  remote_page_port: 8765  # Seiten-Server über SSH; 0 = aus (Einstellungen → Paths)
  intro_animation: true   # Startup-Intro „Glitch & Scanline Reveal" (false = überspringen)
```

`auto` erkennt das Terminal; `off` überträgt nie (Datei bleibt am Server);
`iterm2`/`wezterm` erzwingen, falls tmux/SSH den `TERM_PROGRAM`-Marker
verschluckt.

`intro_animation` spielt beim Start eine ~4,5 s lange Cyberpunk-Glitch-/
Scanline-Enthüllung des „AI WORKBENCH"-Logos. Beliebige Taste oder Klick
überspringt sie; `false` deaktiviert sie komplett (z. B. auf langsamen oder
Headless-Systemen).

Während das Terminal geprüft wird und die Panes starten, erscheint sofort ein
statischer Boot-Screen (Wortmarke, Version und eine Statuszeile wie
„probing terminal...") — es gibt keinen schwarzen Bildschirm mehr vor dem
Intro. Der Boot-Screen wird immer angezeigt, unabhängig von `intro_animation`.

**Verifikation:**

```bash
ai-workbench --open-diag
```

Meldet SSH-Status, erkannte Terminal-Capability, die rohen Environment-Marker,
das effektive Export-Verzeichnis und den konfigurierten Modus. Hinweis: Unter
tmux zusätzlich `set -g allow-passthrough on` (tmux ≥ 3.3) nötig.

### Mehrzeiligen Text einfügen

Das Einfügen verhält sich in allen drei PTY-Bereichen gleich, unabhängig davon,
wie du es auslöst — über das Einfügen des Terminals selbst (`Cmd+V` unter macOS,
`Ctrl+Shift+V` unter Linux), über **F11** Universal Paste oder per Rechtsklick.
Der Text kommt als ein Block an, sobald das Programm im Bereich Bracketed Paste
anfordert; Claude Code, OpenCode, Pi, Codex, `fish` und `vim` tun das. Zeilen-
umbrüche im eingefügten Text bleiben Zeilenumbrüche und schicken die Eingabe
nicht mehr vorzeitig ab.

Fordert ein Programm kein Bracketed Paste an, geht der Text als einfache
Tastenanschläge hinaus — seine Zeilenumbrüche wirken dann wie Enter. Das ist
Verhalten dieses Programms, keine Einschränkung der Workbench.

### Clipboard-Fehlerbehebung (Debian / Xfce / Kitty / XRDP)

Die Zwischenablage nutzt eine Fallback-Kette: `arboard` → `xclip` → `xsel` →
`wl-copy` → OSC 52 (Kopieren) bzw. `arboard` → `xclip -o` → `xsel -b -o` →
`wl-paste` (Einfügen). Auf Linux ohne installierten Helfer warnt beim Start ein
gelbes Footer-Banner.

```bash
sudo apt install xclip xsel xfce4-clipman-plugin
pgrep -af xrdp-chansrv      # muss laufen (Standard bei xrdp)
# ~/.config/kitty/kitty.conf:
clipboard_control write-clipboard write-primary read-clipboard read-primary no-append
```

Mit installiertem `xclip` wählt die App automatisch die `SubprocessFirst`-Strategie
und schreibt direkt in die X11-Selection — genau den Pfad, den `xrdp-chansrv` in
den RDP-Kanal spiegelt. **F11 Universal Paste** umgeht Kittys Bracketed-Paste-Brücke,
wenn diese unter XRDP das System-Clipboard nicht lesen kann. `ai-workbench
--clipboard-diag` zeigt die aktive Strategie, Helfer-Pfade, relevante Umgebungs-
variablen und einen Copy/Paste-Roundtrip-Test. Strategie überschreibbar via
`CLAUDE_WORKBENCH_CLIPBOARD=osc52|arboard|subprocess`.

### Agent-Status in Terminal-Hosts (Herdr)

Hosts wie Herdr zeigen Coding-Agenten in einer Seitenleiste. Ein Agent meldet
seinem Terminal über Program-Status-Meldungen (OSC 7501), was er gerade tut,
und Claude Code sendet sie nur, wenn das Terminal auf seine Anfrage antwortet.

Beim Start fragt die Workbench das äußere Terminal, ob es das Protokoll
unterstützt (`program status probe` in `update.log`). Wenn ja, beantwortet der
AI-Bereich die Anfrage des Agenten und reicht seine Meldungen an den Host
weiter. Der Agent erscheint dann mit seinem Zustand in der Liste des Hosts.
Endet der Agent, wird er neu gestartet, per F8 ersetzt oder die Workbench
beendet, verschwindet der Eintrag wieder. Weitergereicht wird nur der
AI-Bereich; auf Terminals ohne Unterstützung ändert sich nichts, und es werden
keine zusätzlichen Bytes gesendet.

### Tastenkürzel-Prüfung

Ein Terminal-Host kann eigene Tasten belegen. Eine solche Taste erreicht die
Workbench nie, und das Kürzel darauf bleibt stumm wirkungslos — Herdr benennt
im Standard zum Beispiel mit `F2` einen Tab und mit `Shift+F2` einen Space um.

Die Prüfung vergleicht die Kürzel der Workbench mit Herdrs Tastenbelegung
(`~/.config/herdr-app/keys.json`) und listet auf:

| Zeichen | Bedeutung |
|---------|-----------|
| ✗ | Herdr führt auf dieser Taste einen eigenen Befehl aus; die Workbench bekommt sie nie |
| ! | Eine Herdr-Taste tippt ein Workbench-Kürzel (`Cmd+Links` sendet `Ctrl+A`, das Autosave umschaltet) |
| ✓ | Die Taste wird an das Terminal durchgereicht, die Workbench erhält sie |

Außerdem steht dort, ob die Workbench selbst eine Taste doppelt vergibt.

Zu finden ist sie als letzter Abschnitt der **F12**-Hilfe oder in der Shell:

```bash
ai-workbench --shortcut-diag    # Exit-Status 1, wenn eine Taste belegt ist (✗)
```

Um ein ✗ aufzulösen, wird die Taste im Abschnitt `terminal` von Herdrs
Tastendatei an das Terminal durchgereicht. Herdr lädt die Datei bei jeder
Änderung neu:

```json
"terminal": {
  "f2": "terminal",
  "shift-f2": "terminal"
}
```

Geprüft wird nur Herdr. Kürzel, die das Betriebssystem oder ein anderes
Terminal abfängt, sind von hier aus nicht sichtbar; `ai-workbench --key-diag`
zeigt, welche Tasten ein Terminal tatsächlich liefert. Der
Einrichtungsassistent führt Herdr als optionalen, empfohlenen Host und zeigt
bei installiertem Herdr die Zahl der Kollisionen.

### Absturzprotokoll

Wenn sich die Anwendung merkwürdig verhält — ein Pane aktualisiert sich nicht
mehr, oder die Darstellung zerfällt — hilft das Absturzprotokoll:

```bash
cat ~/Library/Caches/ai-workbench/crash.log     # macOS
cat ~/.cache/ai-workbench/crash.log             # Linux
```

Dort wird jeder interne Fehler mit Thread, Quellcode-Position und Backtrace
festgehalten. Eine Meldung im Terminal würde vom nächsten gezeichneten Bild
überschrieben — diese Datei ist also die einzige Stelle, an der die Spur
erhalten bleibt. Scheitert eine Hintergrund-Aufgabe, zeigt der Footer ein rotes
`⚠ internal error — see crash.log`: die Anwendung läuft weiter, aber was diese
Aufgabe erledigt hat (ein Pane, die Zwischenablage), steht still. Bitte die
Datei bei Fehlermeldungen mitschicken.
