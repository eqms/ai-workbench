# Release Notes

## Version 1.26.2 (28.12.2026)

Fixes the lookup of installed programs on Windows. Nothing changes on macOS and Linux.

### Fixed

- **[FIX] Windows: programs on the `PATH` are found without typing `.exe`.**
  The lookup searched for `claude` but not for `claude.exe`, so the daily
  Claude update was skipped and the setup wizard could not show where a
  program is installed.

### Changed

- **[CHG] The automated checks also run on every push to `main` and once a
  week**, so a new security advisory for a dependency is noticed without a
  code change.

## Version 1.26.1 (25.12.2026)

Security release: opening, exporting or ignoring files of an untrusted repository can no longer run code, write outside the project or exhaust the memory. Updating is recommended for everyone who browses foreign repositories.

### Security

- **[FIX] A tiny Markdown file could exhaust the memory** (RUSTSEC-2026-0414,
  RUSTSEC-2026-0433). A few hundred bytes of `[[a|]]` grew into gigabytes in
  the `o` preview and the reader view and took all panes down.
  `pulldown-cmark` is updated, and the browser pages no longer parse
  wikilinks: `[[Page]]` is shown as plain text.
- **[FIX] Markdown could run Typst code in the PDF export.** Inline code with
  backticks, text directly after a link and comment characters could reach
  Typst's code mode and read files next to the document into the PDF. All of
  it is text now, and a document can load nothing but image files.
- **[FIX] The `o` preview never opens the original file as a fallback.** If a
  page could not be generated, the file went to the system's default
  application, which for a script can be its interpreter. The type is also
  checked on the target of a symlink: `manual.pdf -> run.command` was started.
- **[FIX] `O` no longer starts an application bundle.** On macOS a folder with
  an extension, such as `.app`, is shown in Finder instead of opened.
- **[FIX] Exports replace a symlink instead of writing through it.** The batch
  export writes predictable names into the browsed folder; a prepared symlink
  could redirect it to a file in the home directory.
- **[FIX] "Add to .gitignore" and "Duplicate" no longer follow symlinks** out
  of the project. File names with control characters are refused for
  `.gitignore`.
- **[FIX] Devices, FIFOs and oversized files are refused everywhere**, not
  only in the preview pane: browser pages and exports (20 MB), page server
  and terminal transfer. `README.md -> /dev/zero` used to end in an
  out-of-memory crash.

### Changed

- **[CHG] Files that are not UTF-8 are shown in the `o` preview**, with
  replacement characters for the bytes that cannot be decoded.
- **[CHG] Dependencies updated**; `cargo audit` reports no vulnerabilities.
  `self_update` 1.4 brings a new signature library, checked against signed
  and unsigned releases.

## Version 1.26.0 (07.12.2026)

The AI pane's Copy dialog copies structured code blocks or just the agent's answer, and says what it copied.

### Added

- **[ADD] Choice of content in the Copy dialog of the AI pane.** The row
  **Copy: [Code] [Answers] [Everything]** replaces the "Code blocks only"
  checkbox; `c` cycles, the options are clickable. **Answers** is new: the
  final answer of each turn as Markdown, without prompts, tool calls and the
  short notes the agent writes between them — the way to pass an answer on.
- **[ADD] The footer says what was copied**, for five seconds: e.g.
  "Copied 10 blocks from tool calls — the answers have no code blocks
  (c: Answers)". A session whose answers have no code blocks used to copy
  only the agent's background commands without a word, which looked like the
  wrong text.

### Changed

- **[CHG] Code is copied as structured Markdown.** Every block is a fenced
  code block with its language (`bash` for commands, the file type for
  written files, the answer's own tag). A tool call's block carries a caption
  with the tool and what the call did, e.g. `**Bash** · Run the tests`. With
  more than one turn, *Code* and *Answers* put a heading
  `## date time · prompt` above each turn. Code that contains a fence of its
  own gets a longer one, so it cannot end the block early.

### Fixed

- **[FIX] Stale copy flash.** A copy right after a Markdown/PDF export, an
  `o` page or a Copy-dialog note — through the Copy dialog, F9 or Shift+F9 —
  could show the earlier message instead of its own line count.

## Version 1.25.5 (07.12.2026)

The F12 help covers everything added since 1.19, and a printable cheatsheet is available in English and German.

### Added

- **[ADD] Cheatsheet as PDF.** `docs/cheatsheet/` holds a two-page A4
  landscape sheet with every shortcut and feature of this version, in English
  and German, linked from the README. The HTML sources sit next to the PDFs;
  print them again with any Chromium browser after a change.

### Changed

- **[CHG] F12 help brought up to date.** New sections for the Copy button and
  its dialog, the reader view's export dialog, use over SSH (Base64 image
  paste, page server) and startup with the command-line options. Pane
  resizing (`Alt+Shift+Arrows`, dragging a border), `Ctrl+F9`, and the file
  browser keys `i`, `q` and `Ctrl+A` are listed. Corrected: `F9` in the
  Terminal copies the last command block, the git remote check is off by
  default, and the `o` preview follows the browser page theme instead of
  always being dark. USAGE.md had the same two outdated statements.

### Fixed

- **[FIX] `Ctrl+C` was listed as quit.** Help, USAGE.md and the about page
  of Settings named `Ctrl+Q/C`; only `Ctrl+Q` quits, `Ctrl+C` goes to the
  pane (to stop a command). The about page also said `F8` for Settings,
  which is `Shift+F8`.

## Version 1.25.4 (07.12.2026)

The preview's Copy dialog offers your last mouse selection.

### Fixed

- **[FIX] A mouse selection in the preview never reached the Copy dialog.**
  It is copied and cleared when the mouse button is released, so by the time
  the Copy button was clicked it was gone. The dialog now offers it as
  **Last mouse selection**, preselected, until the file is left or reloaded
  or the dialog has copied something, so old text is never preselected
  later; a visible mark (editor block, Ctrl+S) still comes first.

## Version 1.25.3 (07.12.2026)

The Copy button no longer covers the end of a preview title with wide characters.

### Fixed

- **[FIX] Copy button over a wide preview title.** The button's room was
  measured in characters, but a CJK character or an emoji takes two terminal
  cells, so with such a file name the button could cover the end of the
  title. The title is now measured in cells, the way the border draws it; when
  both do not fit, the button gives way as before.

## Version 1.25.2 (07.12.2026)

"Code blocks only" leaves out tool calls that failed or never ran.

### Fixed

- **[FIX] Copy dialog copied commands that never ran.** With "Code blocks
  only" the AI pane's copy dialog took the code of every tool call, including
  calls that failed, were rejected or were interrupted. Those are now left
  out; a call that is still running is kept. Without the code filter every
  call is still listed as one line.

## Version 1.25.1 (07.12.2026)

"Code blocks only" in the AI pane's Copy dialog now finds the code you see in the pane.

### Fixed

- **[FIX] Copy dialog of the AI pane reported "no code blocks" in sessions
  full of code.** The filter only looked for fenced blocks in the agent's
  answers, but most of the code an agent shows lives in its tool calls. It now
  also copies their code — shell commands, scripts, written files and edit
  replacements — in session order. When there is still no code, the footer
  says that `c` switches to copying the text.

## Version 1.25.0 (07.12.2026)

A Copy button in the AI pane, the Terminal and the preview puts what you see on the clipboard as plain text, in a few clicks.

### Added

- **[ADD] Copy button in the pane border.** The AI pane, the Terminal and the
  preview show `Copy` on the right of their top border. A click opens a
  dialog that copies plain text — no formatting, no timestamps. Also on
  `Ctrl+F4`, and on `Ctrl+B y` in the Terminal pane. The reader view
  (Shift+F4) stays as it was.
- **[ADD] AI pane and Terminal: copy chosen turns or commands.** The dialog
  lists the same groups and sections as the reader view, with the time
  filter. In the AI pane **Code blocks only** (`c`) is on by default and
  copies just the fenced code blocks of the agent's answers; switched off,
  prompts, answers (Markdown source) and one line per tool call are copied.
- **[ADD] Preview: copy the marked block, the visible lines, the whole file or
  a line range.** The line fields are prefilled with the visible range and
  take digits directly.

## Version 1.24.1 (04.12.2026)

Release builds for Windows compile again, so 1.23.0 and 1.24.0 finally reach GitHub Releases, self-update and Homebrew.

### Fixed

- **[FIX] Windows release builds failed since 1.23.0.** The reader page's
  timestamps used `localtime_r`, which Windows lacks, so the release workflow
  stopped and published neither 1.23.0 nor 1.24.0. On Windows the times are
  now shown in UTC; Linux and macOS keep local time. The page server's token
  no longer depends on `/dev/urandom` there either.

## Version 1.24.0 (04.12.2026)

Browser pages now reach your own machine when the workbench runs on a server over SSH — with any SSH client, Termius included.

### Added

- **[ADD] Page server over SSH.** On an SSH session the workbench serves every
  page it would open — `o` preview, reader view (`Ctrl+B o`, Shift+F4) and
  `Ctrl+X` exports — on `127.0.0.1:8765` of the server. Forward the port once
  per host (`ssh -L 8765:127.0.0.1:8765 user@host`, `LocalForward` in
  `~/.ssh/config`, or Termius → Port Forwarding → Local) and open the address
  the footer shows (for 12 seconds, also put on the clipboard) in your local
  browser. Opening the same file again keeps the address; the address without
  the page name lists all pages of the run.
- **[ADD] Setting `ui.remote_page_port`** (Settings → Paths → "Page Port over
  SSH"), default 8765; the next free port up to nine above is used when it is
  taken, and `0` switches the server off. `ai-workbench --open-diag` prints
  the forward to set up.

### Security

- The server listens on the loopback interface only; every address carries a
  random token created per run, and requests must name `localhost` as host,
  so other users on the server and web pages in your browser cannot read the
  pages. HTML or SVG files served as they are (e.g. `o` on a file from a
  foreign repository) are sandboxed, so their scripts cannot reach the other
  pages. Connections, page count and memory are capped.

### Changed

- **[CHG] iTerm2 / WezTerm** still receive the file in `~/Downloads` in
  addition to the served page. Paths of files left on the server now stay in
  the footer for 12 seconds instead of 2.

## Version 1.23.0 (04.12.2026)

The reader view exports exactly the part you need, with times, and every browser page shares one remembered look.

### Added

- **[ADD] Export selection for the reader view (Shift+F4, `Ctrl+B o`).** The
  number prompt is replaced by a selection dialog. **Export everything** stays
  the default, so a plain Enter behaves as before. **Export selection** takes
  only ticked entries: turns in the AI pane, grouped by working directory and
  git branch (a compaction starts a new group), and commands in the Terminal
  pane, grouped by the shell's working directory. A group ticks or unticks
  all its entries at once. A time filter (**All / Last hour / Today**)
  narrows either choice. Keyboard and mouse both work; the wheel scrolls.
- **[ADD] Timestamps on the reader page.** Every message carries the time
  from Claude Code's session transcript; every terminal command carries the
  time it was entered. The pane notes command times (and the shell's working
  directory) when Enter is pressed — the terminal buffer keeps none itself.
- **[ADD] Group headings** on the page when the export spans more than one
  group.
- **[ADD] Theme and text size in the export dialog.** A **Look** row picks
  Auto / Light / Dark / Sepia (`v`) and the text size (`+` / `-`); the choice
  is saved at once and applies to every browser page the workbench opens.

### Changed

- **[CHG] `o` preview uses the reader page.** Markdown and source files opened
  with `o` get the same theme, text size, margins, toolbar and copy buttons as
  the reader view. Source code is coloured per theme instead of always dark.
  Settings → Document calls the two values **Browser Page Font Size** and
  **Browser Page Theme** now.
- **[CHG] Side margins of the reader page halved.** At every window width the
  left and right margin is now half of what it was.

### Removed

- **[CHG] The "last N lines/turns" prompt.** It counted lines and turns, not
  characters, which made a value like 100 export far more than expected.

## Version 1.22.0 (03.12.2026)

Screenshots reach a remote workbench without any helper.

### Added

- **[ADD] Image paste as Base64.** A paste that consists of a Base64-encoded
  image (PNG, JPEG, GIF, WebP; a `data:image/…;base64,` URL works too) is
  decoded, stored on the host the workbench runs on
  (`~/.cache/ai-workbench/pasted-images/`, mode 0600, kept seven days) and
  replaced by the file path before it reaches the AI or Terminal pane. iTerm2
  offers exactly this for an image in the clipboard ("Paste Base64-encoded
  content"); elsewhere `base64 -i shot.png | pbcopy` does it. This is the
  route that works over SSH: the image travels through the terminal
  connection itself, so no tunnel, daemon or upload is involved. F11 paste
  takes the same path. Ordinary text is never touched — the whole paste must
  be Base64 and decode to a known image signature.

### Changed

- **[CHG] SSH hint** in the footer now points at the Base64 route instead of
  only at `cc-clip`.

## Version 1.21.0 (03.12.2026)

Every dialog and menu can now be operated with the mouse.

### Added

- **[ADD] AI backend menu (startup and F8).** A click highlights a backend, a
  click on the highlighted one starts it. The "Remember choice" checkbox and
  the footer's Enter / Esc are clickable.
- **[ADD] Startup options of Codex, Antigravity, OpenCode and Pi.** Radio
  items, sections and the footer's Enter / Esc are clickable.
- **[ADD] Settings (Shift+F8).** Category tabs, rows, the browser/editor
  dropdown and "Save & Close" / "Close" in the footer are clickable; the wheel
  moves the selection. A click on a row selects it, a click on the selected
  row edits or toggles it.
- **[ADD] File menu (F9).** A click on an entry runs it.
- **[ADD] Fuzzy finder (Ctrl+P).** A click selects a result, a second click
  opens it; the wheel moves the selection.
- **[ADD] Setup wizard.** The footer buttons, the shell list, the backend
  selector, the CLI path fields and "mark as configured" are clickable.
- **[ADD] Input dialogs** (new file, rename, go to path, export, line count):
  "Enter: Confirm" and "Esc: Cancel" are buttons, a click in the text places
  the cursor.

### Fixed

- **[FIX] AI backend menu: any click cancelled it.** At startup that started
  the last-used backend at once, so "Remember choice" could not be set with the
  mouse. A click outside the startup menu now does nothing.
- **[FIX] Startup options of the other agents let clicks through** to the pane
  behind the dialog.
- **[FIX] Settings: any click closed the dialog and dropped unsaved changes.**
  A click outside now closes it the way Esc does, which saves.
- **[FIX] Fuzzy finder showed only the first screenful of results.** Entries
  below it could be selected with the arrow keys but were never drawn; the list
  now scrolls with the selection.

## Version 1.20.0 (03.12.2026)

A check for shortcut collisions, and Herdr as a recommended terminal host in
the setup wizard.

### Added

- **[ADD] Shortcut check.** A terminal host such as Herdr binds keys of its
  own; a key bound there never reaches the workbench, and the shortcut on it
  silently does nothing (Herdr's defaults take `F2` and `Shift+F2`). The check
  reads Herdr's `keys.json` and reports
  - keys Herdr runs a command of its own on,
  - Herdr keys that type a workbench shortcut (`Cmd+Left` sends `Ctrl+A`,
    which toggles autosave),
  - keys already handed to the terminal,
  - and workbench keys assigned twice.

  It is the last section of the F12 help and available from the shell as
  `ai-workbench --shortcut-diag` (exit status 1 on a collision). The fix it
  names: set `"<key>": "terminal"` in the `terminal` section of Herdr's keys
  file.
- **[ADD] Herdr in the setup wizard.** The dependency page lists Herdr as
  optional and recommended: found (with the number of shortcut collisions) or
  not found, with the place to get it. Looked up by install location only;
  nothing is started or installed.

## Version 1.19.0 (03.12.2026)

The content of the Terminal pane and of the AI pane opens as a readable page in
the browser.

### Added

- **[ADD] Reader view for the AI pane and the Terminal pane (Shift+F4,
  `Ctrl+B o` in the Terminal).** Opens the pane content as a formatted page in
  the configured browser, through the same path as `o` (including the transfer
  to the local machine over SSH). A dialog asks how much to show: Enter for
  everything, or a number for the last N lines (Terminal) or turns (AI pane).
  - *AI pane, Claude Code:* built from Claude Code's own session transcript,
    so answers are rendered Markdown. Tool calls are collapsed. The session is
    found through the record Claude Code keeps for the pane's process; when
    the configured command is a wrapper, the most recent session of the
    project is used and the page says so.
  - *Terminal pane:* the scrollback, split into command/output blocks at each
    shell prompt.
  - *Copy buttons* on every code and output block; a command is copied without
    its prompt glyph, an agent answer as Markdown source.
  - Other agents have no transcript reader yet and show the pane's screen
    text instead.
  - *Text size and theme:* **Reader View Font Size** (default `17px`) and
    **Reader View Theme** (`auto`, `light`, `dark`, `sepia`) in Settings →
    Document, stored as `document.reader.*`. The page has A−/A+ and a theme
    list for the open view. The user's own messages are rendered as Markdown
    too, with their line breaks kept.
- The page treats pane content as untrusted: text is escaped, raw HTML in
  Markdown is neutralized, and a Content-Security-Policy allows only the
  page's own script and no network access.

### Fixed

- **[FIX] `pty.scrollback_lines` is applied.** The setting (Settings →
  General → Scrollback) existed but every pane ran with a fixed history of
  1000 lines. It now sets the history depth of all three PTY panes, clamped to
  100–100000. A changed value applies to panes started afterwards — restart
  the workbench or the pane. This is also how far back F9 in the Terminal pane
  and the reader view can reach.

### Changed

- New direct dependency `serde_json` (already part of the build through other
  crates) for reading the transcript.

## Version 1.18.0 (17.11.2026)

The Claude startup dialog works with the mouse and remembers its choices per
project.

### Added

- **[ADD] Mouse support in the Claude startup dialog.** A click selects a
  permission mode, model or effort; a double-click on a permission mode starts
  Claude right away. **Starten** and **Gemerkte Werte** in the footer are
  buttons that do what Enter and Esc do.
- **[ADD] Startup choices are remembered per project.** Enter stores permission
  mode, model and effort for the project the workbench was launched in — the
  nearest directory above containing `.git`, otherwise the launch directory —
  and preselects them on the next start there. Also applies when the dialog is
  switched off. Stored in `~/.config/ai-workbench/session.yaml` under
  `projects`, never inside the repository. A project without its own entry
  starts with the most recent choice made anywhere (`claude.default_*` in
  `config.yaml`, as before). The dialog title names the project.

### Changed

- **[CHG] Session name and worktree removed from the startup dialog.** The
  dialog no longer passes `--name` or `--worktree`, and the config keys
  `claude.default_session_name` / `claude.default_worktree` are ignored (they
  still load, so existing files stay valid). A value left there could otherwise
  keep starting Claude in a worktree with no visible field to clear it. Put the
  flag into `pty.claude_command` to use it permanently.

### Fixed

- **[FIX] A click on the startup dialog started Claude in `default` mode.**
  Any mouse press — inside the dialog as well as outside — closed it and
  started Claude with permission mode `default`, ignoring both the selection
  and the saved value. Clicks outside the dialog are now ignored.
- **[FIX] Dialog layout.** The inner padding did not account for the border,
  leaving two empty rows at the bottom; the dialog is four columns wider so
  the `auto` description is no longer cut off.

## Version 1.17.0 (11.11.2026)

The pull hint at startup is back as an opt-in, and the file browser got the
navigation it was missing.

### Added

- **[ADD] Remote check for the launch directory (`git.check_on_startup`).**
  Until v1.10.0 the workbench fetched every repository the file browser
  entered and offered a pull when the branch was behind. v1.10.0 turned that
  off by default (`git.auto_fetch`), because a fetch runs the browsed
  repository's own git configuration — and with it the hint disappeared for
  the directory you start in as well. The new option fetches only the
  repository the workbench was started in, once per start, and shows the
  familiar "Branch … is N commits behind remote. Pull now?" dialog. It never
  follows navigation. Off by default; switch it on under
  **Settings (F8) → General → Check Git Remote at Startup** or with
  `git.check_on_startup: true`. The dialog waits until the startup screens
  (intro, AI CLI launcher, Claude start dialog, setup wizard) are closed.
- **[ADD] File browser: page and jump keys.** PageUp/PageDown move one page,
  Home/End and `g`/`G` jump to the first and last entry.
- **[ADD] File browser: re-root the tree.** `L` makes the selected directory
  the root of the tree (for a file: its directory), `H` moves the root up one
  level. Deep trees no longer have to be read at the right edge of the pane.
- **[ADD] File browser: one click on the arrow or folder icon** expands or
  collapses a directory. A double-click on the row still works; its time
  window is configurable (`file_browser.double_click_ms`, default 300).

### Changed

- **[CHG] Enter on a file moves the focus to the preview.** It used to do
  nothing, because the file was already shown.
- **[CHG] Moving the tree up one level keeps your place.** Left on a top-level
  entry (or Enter on `..`) used to collapse every open directory and select
  `..`. Open directories now stay open and the directory you came from stays
  selected.
- **[CHG] New file, new directory, open in Finder (`O`) and pull (F9 → `p`)
  act on the selected entry.** They used to act on the directory that was
  expanded or collapsed last, which could be far from the highlight.

### Fixed

- **[FIX] Collapsing a directory no longer sends the terminal into it.**
  Enter on an open directory closed it but still made it the current
  directory and sent `cd` to the terminal pane. Collapsing now returns to the
  parent directory.
- **[FIX] The pull dialog names the repository that was checked.** If you
  navigated into another repository while the fetch was still running, the
  dialog would have pulled the repository you were in by then.
- **[FIX] "Add to .gitignore" outside a repository** writes the entry next to
  the ignored path instead of into the directory expanded last.
- **[FIX] USAGE listed `g` as "Go to path" in the file browser.** That key was
  never bound there; the function lives in the file menu (F9 → `g`).

## Version 1.16.0 (09.11.2026)

The agent in the AI pane now shows up in terminal hosts such as Herdr.

### Added

- **[ADD] Program status relay (OSC 7501) for the AI pane.** Herdr lists
  coding agents from the status reports they write to their terminal
  (`ESC ] 7501 ; state=working:app=claude-code ST`). Claude Code sends those
  reports only after the terminal answers its query `OSC 7501 ; ?`. Inside
  the workbench the agent talks to the embedded terminal emulator, which
  neither answered nor passed anything on, so the agent was missing from the
  host's agent list in every directory.
  At startup the workbench now asks the outer terminal whether it speaks the
  protocol (the query is followed by a DA1 request, so terminals without
  support answer at once instead of running into a timeout; the result is
  logged as `program status probe` in `update.log`). With support, the AI
  pane answers the agent's query with the host's own capability reply and
  forwards every report to the host. The UI thread writes them between two
  frames, so a sequence never lands inside a frame. Only printable ASCII up
  to 4 KB is forwarded, so a pane cannot smuggle control sequences to the
  host. When the agent exits, is restarted or replaced via F8, or the
  workbench quits, the relay sends `state=clear` so no stale entry remains.
  LazyGit and the terminal pane are not relayed. On hosts without support
  nothing changes.

### Fixed

- **[FIX] `--config <file>` no longer overwrites the user's configuration.**
  Since 1.15.0 the named file is loaded, but every save — confirming the
  Claude startup dialog, toggling panes, the settings dialog — still went to
  `~/.config/ai-workbench/config.yaml` and replaced it with the test
  configuration. Saves now go back to the file given with `--config`, and
  the wizard shows that path.

## Version 1.15.0 (25.10.2026)

Audit release: two data-loss/crash fixes from the project health audit, an
event-driven redraw loop, and the dependency backlog (13 open RustSec
advisories, a `deny.toml` that current cargo-deny no longer parsed).

### Fixed

- **[FIX] "Copy to" no longer empties the source file.** The dialog is
  pre-filled with the current directory, so confirming it with Enter copied
  the file onto itself — and `fs::copy(a, a)` truncates `a` to 0 bytes. Copy,
  Move and Rename now refuse a target that resolves to the source or that
  already exists, and report it in the footer instead of a silent log line.
  "New file" uses `create_new`, so it can no longer blank an existing file of
  the same name. A case-only rename (`Foo` → `foo`) stays allowed.
- **[FIX] Preview search with a non-ASCII first character crashed the app.**
  `Ctrl+F` and a query starting with `ü`, `ä` or `€` advanced the match
  cursor by one byte, landed inside the character and panicked on the UI
  thread, taking unsaved editor content with it. Search and Replace-all now
  share one helper that works on character boundaries; case-insensitive
  matches are mapped back to the original line, so lowercasing that changes
  byte length (`İ`) cannot produce an invalid slice either. Matches are
  non-overlapping, as in other editors.
- **[FIX] Self-update picks the newest release across a major bump.** The
  update check already reported the highest version; the installer could stop
  at the current major line. Both now agree.

### Changed

- **[CHG] The event loop paints only when something changed.** It still
  polls input every 16 ms, but a frame is drawn only after an input event, PTY
  output (each pane's reader thread raises a flag), the file-browser refresh,
  or at most every 250 ms as a catch-all for flash messages and background
  job results. The intro keeps its full frame rate. Measured over 20 s with
  one idle pane and the same config: CPU drops from about 9 % to 1.5 %, and
  with the intro off the loop paints about 3.5 frames per second and writes
  8 KB to the terminal instead of 95 KB.
- **[CHG] `self_update` 0.44 → 1.3**, which lifts `zip` to 9.x (closes
  RUSTSEC-2026-0367/0368/0369) and `zipsign-api` to 0.2. Lockfile bumps for
  `rustls` 0.23.46, `rustls-webpki` 0.103.16, `webpki-roots` 1.0.11,
  `quinn-proto` 0.11.19, `tokio` 1.54.1 and the yanked `clipboard-win`.
  `cargo audit` reports no vulnerabilities; remaining warnings are
  unmaintained transitive crates without a fix (`ttf-parser`, `rustybuzz`,
  `bincode` 1, `paste`, `unsafe-libyaml`, `yaml-rust`).
- **[CHG] `deny.toml` works with current cargo-deny again.** The removed
  `vulnerability`/`notice` keys are gone, `unmaintained` uses the new
  `workspace` scope, `ttf-parser` (RUSTSEC-2026-0192, dev-only, no fix) is
  ignored with a reason, and three permissive licenses that transitive crates
  already carried (`BSL-1.0`, `MPL-2.0`, `CDLA-Permissive-2.0`) are allowed.
  The CI `deny` job had been failing on the config parse.
- **[CHG] No more tool probes on a normal start.** Outside the first-run
  wizard the background dependency check fed exactly one thing, the Linux
  clipboard warning, yet it ran `--version` on every AI CLI — several of them
  Node programs that each boot a runtime — plus a `which` per hit, about a
  dozen subprocesses competing with the AI pane for CPU during startup. A
  normal start now only looks up the four clipboard helpers on PATH, inline
  and without a process. The wizard keeps the full check with versions; its
  path lookup no longer shells out to `which` either.
- **[CHG] The file-browser refresh spawns one git process instead of four.**
  Every two seconds the browser re-reads its tree and refreshes the git
  status, synchronously on the UI thread. Repository root and branch now
  come from a `.git` walk-up and a read of `HEAD` (worktrees and detached
  heads included); only `git status --porcelain` is still a subprocess. In
  the idle profile this refresh was three quarters of the remaining CPU.
- **[CHG] `--config <file>` works.** The flag was parsed and then ignored;
  the loader always used `./config.yaml` (if approved) or the home config.
  An explicitly named file is now loaded as is — read-only, Settings still
  save to the regular location. The equally dead `--session` flag is gone.
- **[CHG] Dropped the unused direct dependencies** `typst-library`,
  `comemo` and `ecow`; they still arrive transitively through `typst`.

## Version 1.14.2 (11.10.2026)

### Fixed

- **[FIX] File names and paths can no longer inject script into the browser
  preview.** The HTML pages generated for "open in browser" escaped the file
  content but inserted names verbatim. A file called
  `<img src=x onerror=alert(1)>.rs`, a Markdown file with such a name, or a
  directory named `x" onerror="…` that contains a Markdown file with images
  ran script when the page opened. The page title, file name, language label,
  resolved image paths and rewritten links between `.md` files are now
  HTML-escaped.
- **[FIX] Markdown links with a script scheme are disarmed.** `javascript:`,
  `vbscript:` and `data:` link targets are replaced by `#` — regardless of
  case or embedded whitespace such as `java\tscript:`, which browsers ignore
  too. Ordinary links are unchanged.

## Version 1.14.1 (11.10.2026)

### Added

- **[ADD] Settings switch for Claude's startup screen.** *Settings → General →
  Show Claude Start Dialog* turns the permission/model/effort screen on or
  off; it was only reachable as `claude.show_permission_dialog` in
  `config.yaml` before. With it off, Claude starts straight away with the
  values last confirmed in that screen, which `Enter` stores as
  `claude.default_*` — including a session or worktree name, so clear those
  first if they should not be reused. Together with "Remember choice" from
  v1.14.0, a start can now go straight into Claude with no screen at all.

## Version 1.14.0 (11.10.2026)

### Added

- **[ADD] "Remember choice" in the AI CLI chooser.** The chooser that opens
  when `ai-workbench` starts without a backend argument now has a checkbox,
  toggled with Space. Confirming with it ticked — Enter, or Esc for "last used"
  — stops the chooser from appearing: later starts resume the last-used CLI
  directly. *Settings → General → Ask for AI CLI at Startup* turns the chooser
  back on. Stored as `ui.choose_backend_at_startup`; existing config files
  without the key keep the chooser. A positional backend argument still wins,
  and the F8 runtime switch is unchanged.

### Fixed

- **[FIX] A repository's `uploadpack` setting no longer runs on fetch or
  pull.** For a remote that is a local path, git runs
  `remote.<name>.uploadpack` through `sh -c`. A directory tree that arrives
  with its `.git/` (an archive rather than a clone) could set it to any
  command, and both the background fetch and the confirmed "Pull now?" ran it.
  Both now pass `--upload-pack=git-upload-pack`, which overrides the
  repository's config; for ssh and https remotes this only restates the
  default.

## Version 1.13.2 (09.10.2026)

### Fixed

- **[FIX] Previewing a special file can no longer freeze or exhaust the
  workbench.** The preview read any selected entry in full on the UI thread. A
  cloned repository with `README.md -> /dev/zero` filled memory until the
  process died, and a FIFO blocked the UI forever. Files are now opened
  non-blocking and checked on the open handle, so devices, FIFOs and sockets
  are rejected before a byte is read. Files over 5 MB show a placeholder instead
  of their content, and the read itself is capped too.
- **[FIX] A placeholder can no longer overwrite a file.** Edit mode only
  checked that the path was a regular file, so a binary file could be opened in
  the editor and saved back as the text `[Binary or unreadable file]`. Editing
  now requires the complete text to have been loaded.

## Version 1.13.1 (09.10.2026)

### Fixed

- **[FIX] A directory name can no longer run commands in the Terminal pane.**
  When the file browser changes directory, the workbench types `cd '<path>'`
  into the shell. Shell quoting neutralises `$(…)`, backticks and `;`, but not
  control characters: the shell's line editor acts on Ctrl-U, Ctrl-C or an
  escape sequence as a keystroke before the quotes are ever parsed. A cloned
  repository containing a directory named `x<Ctrl-U>touch /tmp/pwn #` therefore
  ran `touch /tmp/pwn` as soon as you entered it (reproduced with bash). Paths
  containing any control character are now never typed into a pane — neither
  for the directory sync nor for "insert path at cursor"; the skip is logged.
- **[FIX] Pasted text can no longer break out of a bracketed paste.** The
  paste markers were removed with one replace pass, so a crafted clipboard
  payload (`ESC[20` + `ESC[201~` + `1~`) reassembled an end marker and the rest
  of the paste ran as typed input. Every escape character is now dropped from
  the payload after the markers are removed.
- **[FIX] "Send selection to AI" strips control characters.** Only carriage
  returns were removed before; escape sequences and Ctrl-keys from a previewed
  file reached the AI CLI's line editor. Everything except newline and tab is
  now filtered out.
- **[FIX] CI clippy passes again.** A hand-written `Default` impl from v1.13.0
  (`AgentStartupState`) failed `clippy -D warnings`; it is now derived.

### Changed

- **[CHG] `rustls` 0.23.43 → 0.23.45** (RUSTSEC-2026-0285, TLS 1.3 handshake
  messages accepted across encryption levels). It sits on the self-update
  download path via `self_update` → `reqwest`; `cargo audit` is clean again.

## Version 1.13.0 (30.08.2026)

### Added

- **[ADD] Interactive AI CLI launcher and backend-specific welcome screens.**
  Starting without a positional backend now opens a chooser before any AI PTY
  is spawned. Claude keeps its structured permission/model/effort screen;
  Codex, OpenCode, Pi and the new Antigravity (`agy`) backend offer wide,
  Claude-style forms with Tab-selectable CLI-specific sections and editable
  model/agent fields. Runtime switching with F8 uses the same flow, dangerous
  options are visibly marked, command paths remain editable in Settings, and
  existing config files migrate through Serde defaults.

### Fixed

- **[FIX] Dismissing the initial CLI chooser with the mouse no longer leaves
  the AI pane without a terminal.** The chooser deliberately delays spawning
  the AI PTY until a backend is picked. Pressing `Esc` handled that correctly —
  it applied the configured backend and started the process — but clicking
  outside the menu only closed it, so the pane stayed empty for the rest of the
  session and no keystroke could bring it back. Both input paths now go through
  one shared cancel routine, so they cannot drift apart again; cancelling an F8
  switch still just closes the menu, since a terminal already exists in that
  case.

### Changed

- **[CHG] Dependencies refreshed; one advisory closed.** `h2` was two weeks
  behind a denial-of-service advisory (RUSTSEC-2026-0258), reachable only
  through the update check. The refresh also clears an unsound `lru` release
  and two yanked crates, and drops the vulnerable `quick-xml` copy that the
  clipboard stack pulled in. `cargo audit` reports no vulnerabilities. The
  ignore rationales in `.cargo/audit.toml` and `deny.toml` were corrected to
  match the one path that genuinely remains.

## Version 1.12.1 (27.08.2026)

### Fixed

- **[FIX] The click that brings the window forward no longer answers a
  prompt.** Since v1.11.0 mouse clicks are forwarded to applications that track
  the mouse, and Claude Code enables tracking for its question dialogs. Coming
  back from another application and clicking into the pane therefore submitted
  an answer instead of just activating the window — the click was meant for the
  window, not for the prompt. Focus reporting (DECSET 1004) is now enabled, so
  a button press within 500 ms of the window regaining focus only moves focus to
  the pane under the cursor; its drag and release events are dropped with it, so
  an application that never saw the press does not see a release either. The
  next click reaches the application normally. Wheel events are never
  suppressed, clicks inside the workbench are unaffected, and terminals without
  focus reporting behave exactly as before.

## Version 1.12.0 (27.08.2026)

Two defects that made the application look broken from the outside: a caught
rendering panic still tore the terminal down, and a multi-line paste into the
AI pane arrived truncated.

### Fixed

- **[FIX] A caught panic no longer destroys the terminal.** Markdown rendering
  runs inside `catch_unwind` precisely so a library panic degrades to raw text
  instead of taking the pane down. But `catch_unwind` only stops the unwind —
  the panic hook still runs first, and on the UI thread it restored the
  terminal: alternate screen left, raw mode off, while the event loop kept
  drawing over the shell's scrollback. The fallback worked; the display did
  not. `crashlog::expect_panic()` now marks such a scope, and a panic inside it
  is written to the crash log without touching the terminal and without
  flagging the session as crashed. v1.11.1 fixed the same corruption for
  background threads; this closes the caught-panic case on the UI thread.

- **[FIX] Markdown with a task list after a code block no longer panics.**
  tui-markdown 0.3.8 inserted a task-list marker at index 1 of a line that had
  no spans (`insertion index (is 1) should be <= len (is 0)`), which is what
  triggered the crash above when browsing plan documents — 70 files in a single
  local tree hit it. Raised to 0.3.9, which fixes the case; the `catch_unwind`
  guard stays, because a rendering panic must never take the pane down.

- **[FIX] Multi-line paste into the AI pane is no longer truncated.** Cmd+V
  (and any terminal-side paste) reached the Claude/OpenCode/Pi/Codex pane as
  raw bytes, on the assumption that the CLI does not understand bracketed
  paste. Claude Code does request it (`ESC[?2004h`, verified against 2.x), so
  every newline in the pasted block acted as Enter: the first line was
  submitted and the rest was lost. Ctrl+V was unaffected because it forwards
  `0x16` and lets the CLI read the clipboard itself — which is why the two
  paths behaved differently. All three PTY panes now share
  `PseudoTerminal::send_paste()`, which wraps the text only when the inner
  application has announced bracketed paste — the same "the inner app decides"
  rule the mouse routing already follows. Paste markers inside the payload are
  stripped so they cannot end the block early and let the remainder run as
  typed input.

## Version 1.11.1 (26.08.2026)

A panic in a background thread no longer destroys the running UI, and every
panic is now written to a crash log.

### Fixed

- **[FIX] A background-thread panic no longer tears down the terminal.**
  `ratatui::init()` installs a panic hook that restores the terminal on *any*
  panic — including one on a PTY reader thread, the clipboard worker or a
  git-check thread, none of which end the process. The result: the alternate
  screen was left, raw mode and mouse capture were switched off, and the event
  loop kept drawing — painting the UI over the shell's scrollback while the app
  stopped responding to input. It looks exactly like a hard crash, but the
  process is still alive, and the panic message that would have explained it is
  overpainted by the next frame. The hook is now re-installed after
  `ratatui::init()` and only the UI thread may touch the terminal; a background
  panic takes down its own thread and nothing else.

### Added

- **[ADD] Crash log.** Every panic — foreground or background — is appended to
  `crash.log` in the platform cache directory (macOS
  `~/Library/Caches/ai-workbench/crash.log`, Linux
  `~/.cache/ai-workbench/crash.log`) with version, thread, location, message
  and a full backtrace. A TUI overpaints anything written to stderr, so without
  a file on disk a crash left no evidence at all.
- **[ADD] Footer banner for background failures.** When a background thread
  dies, the footer shows a persistent red `⚠ internal error — see crash.log`.
  Without it the loss is silent: the affected pane simply stops updating.

## Version 1.11.0 (15.08.2026)

Mouse clicks now reach the application running inside a pane.

### Fixed

- **[FIX] Clicks reach Claude Code and lazygit.** Claude Code's "Jump to bottom
  (click)" button did nothing in the workbench — and so did every other
  clickable element in Claude Code and lazygit. v0.96.0 taught the workbench to
  forward the mouse *wheel* to an inner application that enables mouse tracking,
  but buttons were never forwarded: a left click was consumed locally for focus
  and text selection, so the `ESC [ <0;col;row M` report the application waits
  for was never sent. Press, drag and release are now routed the same way the
  wheel already was — if the inner application requested mouse tracking
  (DECSET 1000/1002/1003), the event goes to it; otherwise nothing changes and
  the local selection keeps working as before. The press captures the pane, so
  a drag that leaves the pane still reports to the application that received it,
  and the protocol mode is respected (no release reports to an X10-mode app, no
  motion reports without 1002/1003).

### Changed

- **[CHG] In mouse-aware panes the mouse belongs to the application.** Where an
  inner application tracks the mouse, the workbench no longer starts its own
  text selection — Claude Code marks text itself, and that selection was what
  the workbench had been overriding all along. Panes without mouse tracking —
  a plain shell, the preview pane — are untouched: click and drag still selects
  and copies to the clipboard exactly as before.

### Security

- **[ADD] Self-update now verifies release signatures (SEC-01 Half 2 — finding
  closed).** Archives have been signed in CI since v1.6.0, but the client
  installed whatever GitHub served: a compromised release asset would have
  installed itself on every machine at the next auto-update.
  `src/update/install.rs` now embeds `signing/ai-workbench-pub.bin` as
  `RELEASE_PUBLIC_KEY` and passes it to both `Update::configure()` chains, so
  `self_update` rejects any archive that is unsigned or signed with another
  key. The published v1.10.1 asset was verified against the committed key
  before enabling this, confirming binary and CI use the same key. Two
  consequences: signing is now **mandatory** in the release workflow (missing
  `ZIPSIGN_PRIVATE_KEY` fails the job instead of publishing an uninstallable
  release), and `--update-to` targets must be **v1.6.0 or newer**, since
  earlier releases predate signing.
- **[FIX] `SECURITY-NOTES.md` no longer reports two fixed issues as open.**
  "Shell Fallback in Dependency Probe" and "Predictable Temp File Path" were
  still listed as `(MEDIUM — open)` although both were closed in v0.90.0 —
  the shell fallback is gone from `dependency_checker.rs`, and
  `pdf_export.rs:130` uses `tempfile::Builder…tempfile_in()` with `O_EXCL`.
  Both moved to "Closed Findings" with the verifying evidence.

### Internal

- **[CHG] `portable-pty` 0.8.1 → 0.9.0**, which drops the `serial` crate
  (unmaintained since 2017, RUSTSEC-2017-0008) in favour of `serial2` and
  pulls `nix` up to 0.28. No source change was required. Removes the only
  `cargo audit` warning that reached the project through a direct dependency.
- `encode_mouse_button_event()` and `mode_reports()` in `src/terminal.rs`
  (pure, unit-tested) next to the existing `encode_wheel_event()`;
  `PseudoTerminal::send_mouse_button()` writes them past `write_input()` so the
  scrollback position survives, as `send_mouse_wheel()` already did.
- `App::forward_mouse_button()` / `App::pty_pane_rect()` in `src/app/mouse.rs`,
  new `App::pty_mouse_capture: Option<PaneId>` field.
- `wheel_coords_in_pane()` renamed to `pane_cell_coords()` — it now serves
  buttons as well as the wheel.
- 267 unit + 3 CLI tests pass (+4).

## Version 1.10.1 (05.08.2026)

Follow-up review of the v1.10.0 security work. One functional regression, one
gap in the git hardening, and three parsing/robustness defects.

### Fixed

- **[FIX] Pulling is possible again.** v1.10.0 turned `git.auto_fetch` off by
  default, which also removed the only path to `git pull`: the pull dialog was
  raised solely by the automatic remote check, so with the new default nothing
  could reach it. The `GitConfig::auto_fetch` doc claimed "Manual pull (`Ctrl+G`)
  is unaffected", but no such binding exists — `g` in the file menu is "Go to
  path". There is now a real entry: **F9 → `p`**, which asks before pulling and
  works regardless of `auto_fetch` (that setting governs whether *navigating*
  into a repository talks to the network, not whether you may ask it to).
- **[FIX] `git pull` no longer runs the repository's hooks.** `git_command()`
  pinned six config keys but not `core.hooksPath`, so confirming the pull dialog
  in a tree you had only navigated into executed `.git/hooks/post-merge`. Clones
  do not carry hooks, but an unpacked archive containing `.git/` does. Now
  pointed at a path that is never a directory, verified against a real
  `post-merge` hook. Hooks are disabled for *our* git calls only — the Terminal
  and LazyGit panes run git unpinned.
- **[FIX] The trust check and the config load no longer read the file twice.**
  `local_config_status()` hashed one read of `./config.yaml` and
  `load_config_checked()` then parsed a second, so what was approved and what was
  loaded could differ. New `read_and_classify_local_config()` reads once and
  hands the bytes to the caller; `save_config()` likewise pins the bytes it just
  wrote instead of re-reading them.
- **[FIX] Paths with non-ASCII characters get their git color back.**
  `core.quotePath` was left at its default, so `git status --porcelain` returned
  `"\303\234bung.txt"` for `Übung.txt` — a path that never matches anything on
  disk, leaving the file rendered as clean. Now pinned to `false`.
- **[FIX] A localized git no longer turns a missing remote into an error.** The
  "no remote configured" branch matches on English stderr (`Could not resolve`);
  under a German locale it fell through to the error path. `git_command()` now
  sets `LC_ALL=C`.
- **[FIX] An unreadable-but-present `config.yaml` is reported.** When
  `canonicalize()` failed, `local_config_status()` returned `Absent`, which
  suppressed the "your config is being ignored" warning. It now returns
  `Untrusted` — still fail-closed, but visible. Trusting and loading also agree
  on UTF-8 handling now, so a file with invalid UTF-8 can no longer be approved
  and then abort startup.

### Changed

- `MenuBar` indices are derived from a single `ITEM_COUNT` constant with a
  `debug_assert` against the rendered list; the wrap-around bounds were
  duplicated magic numbers. 4 new unit tests (263 total).

## Version 1.10.0 (29.07.2026)

Security release. Two issues let a directory you merely *open* decide what code
ai-workbench runs. Both are fixed by making the dangerous behavior opt-in, so
this release changes defaults — see "Changed" for what you may need to re-enable.

### Security

- **[FIX] A repository-local `config.yaml` is no longer trusted automatically.**
  `load_config()` read `./config.yaml` from the working directory with the
  highest priority and no provenance check. That file sets `pty.claude_command`,
  `pty.lazygit_command` and `terminal.shell_path`, which are spawned as processes
  at startup — so cloning an untrusted repository and starting the workbench in it
  was enough to run attacker-chosen binaries in all three panes, silently.

  A repo-local config is now ignored until you approve it once:

  ```bash
  ai-workbench --trust-local-config    # review the file first, then approve
  ```

  The approval is pinned to the file's exact content (SHA-256) and its
  canonical path, recorded in `~/.config/ai-workbench/trusted_configs.yaml`
  (mode 0600). Editing the file — or a `git pull` that rewrites it — drops the
  approval, so a config cannot be swapped out under an existing trust. When a
  local config is skipped, startup prints a warning to stderr naming the file and
  the command to approve it. Saving settings writes to the repo-local file only
  while it is trusted, and re-pins the hash afterwards; otherwise settings go to
  the XDG config as before.

- **[FIX] `git fetch` no longer runs automatically when browsing into a repository.**
  Entering a directory in the file browser triggered an immediate background
  `git fetch`, which executes the *target repository's own* configuration.
  `remote.<name>.url = ext::sh -c '…'`, `core.sshCommand`, `core.gitProxy` and
  `credential.helper` are all command-execution vectors, so navigation alone was
  enough to run code chosen by the browsed tree. Git's `safe.directory` guard does
  not cover this: it only rejects repositories owned by a *different* user, and an
  unpacked archive or fresh clone is owned by you.

  Auto-fetch is now off by default and opt-in per config:

  ```yaml
  git:
    auto_fetch: true   # only for trees you control
  ```

  Local git status colors and the branch indicator are unaffected — they never
  needed the network. Manual pull (`Ctrl+G`) is unchanged.

- **[FIX] All git invocations are hardened against repository-supplied config.**
  Every `git` call now pins `core.fsmonitor=false`, `core.sshCommand=ssh`,
  `core.gitProxy=`, `core.pager=cat`, `credential.helper=` and
  `protocol.ext.allow=never` on the command line, where repo config cannot
  override them, plus `GIT_TERMINAL_PROMPT=0` / `GIT_ASKPASS=` / `GIT_PAGER=cat`
  to keep git non-interactive. Verified against a repository configured to run a
  `core.fsmonitor` helper on `git status` and an `ext::sh -c` remote: both execute
  without the flags and are blocked with them.

  This shrinks the surface but does not close it — `.gitattributes` plus a
  `filter.<name>.clean` entry can still run a command during `git status`, and git
  offers no single switch to disable all filters. That residual risk is why
  `git.auto_fetch` defaults to off rather than relying on hardening alone.

### Changed

- **[CHG] Dependency advisories are now triaged in-repo.** `.cargo/audit.toml` and
  the `[advisories] ignore` list in `deny.toml` document two `quick-xml` DoS
  advisories (RUSTSEC-2026-0194 / -0195) as unreachable, with the dependency paths
  that make them so: typst's CSL bibliography parser, which never sees user input
  because the Typst source is generated internally, and the build-time
  `wayland-scanner` proc-macro. Neither is resolvable via `cargo update`
  (`citationberg` pins `^0.38`, `wayland-scanner` pins `^0.39`). Re-verify with
  `cargo tree -i quick-xml` whenever the lockfile changes.
- **[CHG] `timeout-minutes` added to the `audit` and `deny` CI jobs**, the two that
  were missed in the v1.9.1 sweep.
- New dependency: `sha2` 0.10, used only for content-pinning the config trust
  allowlist.

### Fixed

- **[FIX] The SSH image-paste setup instructions no longer assume a macOS client.**
  Wizard step "SSH Image Paste", `--ssh-paste-diag` and the USAGE.md sections told
  every user to run `brew install shunmeicho/tap/cc-clip` "on your Mac". The wizard
  runs on the *remote* host and cannot know the client's OS, so Linux users were
  handed a command that does not exist for them. The instructions now say "on your
  local machine" and list both installs (`brew` for macOS, `cargo install cc-clip`
  for Linux). Text only — no behavior change; the helper detection, the port-9998
  reachability check and the `[m] mark as configured` flag are untouched.
- **[FIX] The remote export/preview transfer no longer calls the SSH client a Mac
  either.** The iTerm2 OSC 1337 file transfer works from any host running iTerm2
  or WezTerm — WezTerm ships for Linux — but the footer flash, `--open-diag`
  output and USAGE.md all said "your Mac". Now "your local machine" / "local
  `~/Downloads`". Text only.

## Version 1.9.4 (28.07.2026)

### Added

- **[ADD] Two new AI backends: `ollama-opencode` and `ollama-pi`.** You can now launch OpenCode and Pi through Ollama directly from the workbench. Both appear as separate entries in the F8 backend menu ("OllamaOC" / "OllamaPi") and have their own dedicated Settings fields under Shift+F8 → Paths: "Ollama OpenCode Command" and "Ollama Pi Command". Defaults are `ollama launch opencode` and `ollama launch pi`; add `--model ...` in Settings or `config.yaml` to target a specific model, e.g.:
  ```yaml
  pty:
    ollama_opencode_command: ["ollama", "launch", "opencode", "--model", "kimi-k2.7-code:cloud"]
    ollama_pi_command: ["ollama", "launch", "pi", "--model", "qwen3.5:cloud"]
  ```
- The CLI accepts `ai-workbench ollama-opencode` and `ai-workbench ollama-pi`; session persistence stores them as `ollama-opencode` / `ollama-pi`.
- The setup wizard now detects `ollama`, lets you configure the Ollama path, and picks the new backends with keys `5` and `6`.

## Version 1.9.3 (28.07.2026)

### Added

- **[ADD] Settings text fields now support a real cursor, arrow navigation, and Command/Ctrl+V paste.** Previously the Settings dialog (Shift+F8) used a plain append-only input buffer: Backspace always removed the last character, there was no cursor position, and paste only worked with `Ctrl+V`. The editor now tracks a char-based cursor, renders the character at the cursor with a reversed-video block (or a trailing block cursor when at the end), and supports `←`/`→`, `Home`, `End`, `Delete`, `Backspace`, plus `Ctrl+V` and `Cmd+V` on macOS. This makes editing long command lines like `opencode --model kimi-k2.7-code:cloud` or `pi --model qwen3.5:cloud` in F8 → Settings → Paths much less frustrating.

### Changed

## Version 1.9.2 (28.07.2026)

### Changed

- **[CHG] Resolve all outstanding `cargo clippy -- -D warnings` failures.** The project no longer builds with the strict clippy profile due to 11 lint errors in test modules and initialization patterns: `items_after_test_module` (`src/browser/opener.rs`, `src/update/check.rs`), `field_reassign_with_default` in five test helpers (`src/config.rs`, `src/setup/wizard.rs`, `src/ui/settings.rs`), and `useless_vec` in semver-selection tests (`src/update/check.rs`). All affected code now uses struct-literal initialization with `..Default::default()`, places test modules at the end of their files, and replaces single-use `vec!` literals with arrays. No runtime behavior changed; this is a maintenance/CI-hardening release.

## Version 1.9.1 (17.07.2026)

### Changed

- **[CHG] CI hardening: `timeout-minutes` on all workflow jobs** (CI-only, no release tag — takes effect from the next `v*` tag). The v1.9.0 release run lost 45 minutes to a hung `rustup` install on the `aarch64-pc-windows-msvc` runner before GitHub reaped the job (no logs uploaded, Create Release + Homebrew jobs skipped). Build jobs in `release.yml` now time out after 25 minutes (~2× the longest observed build, 14 min), Create Release and Update Homebrew Formula after 10; `ci.yml` check/test/clippy get 25, fmt 10. A stuck runner now fails fast and can be retried immediately via `gh run rerun --failed`.

## Version 1.9.0 (17.07.2026)

### Added

- **[ADD] Immediate boot screen — no more black screen at startup.** Previously the terminal went black for 3–5 seconds between launch and the intro animation: `ratatui::init()` blanks the screen (alternate screen), and only afterwards ran the kitty-keyboard probe (up to ~2 s on unresponsive terminals) and `App::new()` synchronously before the first frame. The new `ui::boot_screen` module paints an instant frame right after terminal init — the "AI WORKBENCH" block wordmark in the intro's stabilized cyan style, version, and a status line ("probing terminal..." → "initializing panes...") — so startup shows immediate feedback and flows seamlessly into the intro animation. `App::new` duration is now logged to `update.log` for startup profiling.

### Changed

- **[CHG] Startup dependency check moved off the critical path.** `DependencyReport::check()` (~12–20 sequential subprocess spawns probing git/claude/opencode/pi/codex/lazygit and shells) ran synchronously — and, due to `WizardState`'s eager `Default`, effectively **twice** on every launch (three times on first run). It now runs once on a background thread via the existing `JobState` pattern (`check_async()`, polled in the event loop); `WizardState::default()` no longer spawns any subprocesses, and only the first-run wizard performs a synchronous check when it actually opens. The Linux clipboard-helper warning banner is seeded when the background check completes.

### Fixed

- **[FIX] Intro animation no longer starts before it is visible.** `IntroState`'s clock began mid-`App::new()`, so construction time silently consumed part of the ~4.5 s animation budget — the intro appeared to start partway through. `App::run` now re-anchors the clock (`IntroState::restart()`) right before the first frame, so the full glitch → sweep → stabilize sequence plays from the moment it becomes visible.

## Version 1.8.0 (16.07.2026)

### Added

- **[ADD] Codex (OpenAI) as fourth AI backend.** The AI pane can now run OpenAI's `codex` CLI alongside Claude Code, OpenCode, and Pi: launch with `ai-workbench codex`, or switch at runtime via the F8 backend menu (now 4 entries). Codex starts directly (like OpenCode/Pi — no startup dialog); its own flags (`-s` sandbox mode, `-a` approval policy, `-m` model, `--search`) are configurable via the new `pty.codex_command` config field, editable under F8-Settings → Paths → "Codex Command". The setup wizard gained a Codex CLI detection line, path field, backend choice `4`, and confirmation entry. The selected backend persists in `session.yaml` as before (`last_backend: codex`). New `AiBackend::Codex` variant flows through the existing data-driven F8 menu/footer/pane-title/respawn plumbing; Claude-specific paths (permission dialog, daily `claude update`) stay Claude-only via `supports_claude_flags()`. New config field is serde-defaulted (`["codex"]`) — existing config.yaml files load unchanged. 1 new unit test plus extended backend/menu/wizard tests (240 total).

## Version 1.7.1 (16.07.2026)

### Fixed

- **[FIX] Shift+Enter now also inserts a newline when a terminal key binding intercepts it (iTerm2 `/terminal-setup`).** Root cause of "Shift+Enter still submits" on iTerm2 despite v1.7.0: Claude Code's `/terminal-setup` installs a **global iTerm2 key binding** (`GlobalKeyMap`, `0xd-0x20000` → "Send Text: `\n`") that fires *before* the kitty keyboard protocol, so the workbench never sees `CSI 13;2u` — only a bare LF (`0x0a`). Two-part fix: (1) `main.rs` now calls the direct crossterm 0.28 `enable_raw_mode()` after `ratatui::init()` — ratatui 0.30 enables raw mode through its own transitive crossterm 0.29, leaving 0.28's raw-mode bookkeeping stale, which made its parser map bare LF to `Enter` (submit) instead of `Ctrl+J`; the call is a termios no-op but fixes the bookkeeping. (2) `map_key_to_pty` maps `Ctrl+J` (= bare LF in raw mode) in the AI pane to `ESC+CR` (insert newline) — this also repairs Claude Code's own documented Ctrl+J newline shortcut inside the workbench, which previously submitted because the inner PTY runs in legacy keyboard mode. Verified end-to-end with a PTY harness simulating a kitty-protocol terminal: `CSI 13;2u` → `ESC+CR`, bare LF → `ESC+CR`, plain Enter → `CR` (submit) unchanged. 2 new unit tests in `src/input.rs`.

### Added

- **[ADD] `--key-diag` CLI flag.** Interactive keyboard diagnostic (pattern of `--clipboard-diag`): prints terminal markers (`TERM_PROGRAM`, `TMUX`, …), probes kitty-keyboard-protocol support, pushes `DISAMBIGUATE_ESCAPE_CODES`, then echoes every key event the terminal delivers. Pressing Shift+Enter shows immediately whether it arrives as a distinct key, a plain Enter (no protocol support), or a bare LF (a key binding intercepts it — with a pointer to the iTerm2 `/terminal-setup` GlobalKeyMap entry). The startup probe result is now also written to `update.log` (`kitty keyboard probe: …`) instead of failing silently.

## Version 1.7.0 (16.07.2026)

### Added

- **[ADD] Shift+Enter inserts a newline in the AI pane (F4).** The workbench now pushes the kitty keyboard protocol flag `DISAMBIGUATE_ESCAPE_CODES` at startup (guarded by `supports_keyboard_enhancement()`, popped in `restore_terminal()`), so terminals that support the protocol (iTerm2 3.5+, Kitty, WezTerm, Ghostty, Alacritty ≥0.13) report Shift+Enter as a distinct key event. `map_key_to_pty` translates it to `ESC+CR`, which Claude Code and OpenCode interpret as "insert newline" in legacy keyboard mode — the mode the inner PTY always runs in, since the vt100 parser never answers kitty-protocol queries. Scoped to the AI pane only (shell/LazyGit behavior unchanged). On terminals without protocol support (e.g. Terminal.app) nothing changes; the `\` + Enter fallback keeps working everywhere. 6 new unit tests in `src/input.rs`.

### Fixed

- **[FIX] Alt/Option+Enter now inserts a newline in the AI pane.** Previously the ALT branch in `map_key_to_pty` only handled word navigation (Left/Right); Alt+Enter fell through to plain `\r`, silently dropping the ESC prefix. It is now mapped to `ESC+CR` in all PTY panes — this works even without kitty-protocol support.

## Version 1.6.0 (11.07.2026)

### Added

- **[ADD] Release archives are now cryptographically signed (zipsign, SEC-01 Half 1).** The `release.yml` workflow signs every `.tar.gz`/`.zip` with an ed25519 key before publishing (signature embedded in the archive — no sidecar, signed archives still extract normally) and verifies each one against the committed public key `signing/ai-workbench-pub.bin` in CI. The private key lives only as the `ZIPSIGN_PRIVATE_KEY` GitHub Actions secret. **Client-side verification is intentionally NOT enabled yet** — per the SECURITY-NOTES.md rollout order, the next 2–3 releases ship signed first so existing self-updates keep working; enabling `self_update`'s `.verifying_keys()` (Half 2) will be a later major release.

## Version 1.5.0 (11.07.2026)

### Added

- **[ADD] `F8` now opens an AI backend selection menu.** Instead of silently cycling Claude → OpenCode → Pi on each keypress, `F8` opens a modal that lists all three backends with the active one marked `← active`. `F8` or `↑↓`/`j k` move the highlight, `Enter` applies the switch (respawning the AI pane), `Esc` cancels without a change. Backed by the new `BackendSwitchState` (`src/ui/backend_switch.rs`) following the established `visible + selected` dialog pattern, wired through `keyboard/mod.rs` dispatch (before global shortcuts so `F8` cycles the highlight), a new `handle_backend_switch_key` handler, and `drawing.rs`/`mouse.rs` overlay handling. The footer gained an `F8 Backend` button (clickable) in the terminal and file-browser contexts. `Shift+F8` still opens Settings. 4 new unit tests.
- **[ADD] Release helper `scripts/release.sh`.** Bumps `Cargo.toml` + `Cargo.lock`, drafts a `RELEASE_NOTES.md` section from the commit log (grouped by `[ADD]`/`[CHG]`/`[FIX]` prefixes), opens `$EDITOR` to finalize, then commits, tags and pushes both remotes (origin=GitLab, upstream=GitHub) after a confirmation prompt. Supports `--dry-run` and `--no-push`.

### Changed

- **[CHG] GitHub Release body now comes from `RELEASE_NOTES.md`.** The `release.yml` "Generate changelog" step extracts the curated section for the tag's version (pure portable `awk`, trimmed of blank lines) instead of a raw `git log` dump; it falls back to `git log` when no matching section exists. The published release now matches the hand-written notes.
- **[CHG] Refreshed the README.** Replaced the old banner with the new `docs/ai_workbench.png` graphic and removed two pre-existing broken screenshot links. Stripped ~330 lines of embedded `What's New in vX.Y.Z` history (down to v0.59.0, inherited from claude-workbench) in favour of a short pointer to `RELEASE_NOTES.md`; rescued the still-relevant clipboard troubleshooting into `USAGE.md` (EN + DE). Removed the three obsolete PNGs from `docs/`.

### Notes

- Release-archive signing (zipsign, SEC-01) remains a documented follow-up in `SECURITY-NOTES.md`: it is blocked on generating the operator keypair, and client-side verification must wait until 2–3 signed releases have shipped to avoid bricking in-flight self-updates.

## Version 1.4.0 (11.07.2026)

### Added

- **[ADD] Transparentes tägliches `claude update` im Hintergrund.** Beim ersten
  Start pro Kalendertag startet ai-workbench `claude update` als **detachten
  Hintergrundprozess** — vollständig transparent: nichts im TUI, Output geht in
  die Update-Logdatei (`…/ai-workbench/update.log`). Der „schon heute
  gelaufen"-Marker liegt in `session.yaml` (`last_claude_update`, `YYYY-MM-DD`).
  Läuft unabhängig vom aktiven Backend, sofern ein `claude`-Binary auf `$PATH`
  auffindbar ist; nicht-blockierend (Kind wird nie abgewartet). Abschaltbar über
  `claude.daily_update: false` (Default `true`). Neues Modul
  `src/app/daily_claude.rs`, Datums-Key via `footer::today_key()`.
- **[ADD] F8 wechselt das KI-Backend zur Laufzeit.** `F8` rotiert den KI-Bereich
  durch Claude → OpenCode → Pi (`AiBackend::next()`), startet das AI-Pane über
  `cycle_ai_backend()` neu (via `init_claude_after_wizard()`, respektiert den
  Claude-Startup-Dialog bzw. startet OpenCode/Pi direkt) und persistiert die Wahl
  in `session.yaml`. Footer zeigt kurz `✓ Backend: …`. Backend-Wechsel schluckt
  keine bestehende Funktionalität — Pane-Titel und Footer-Label aktualisieren sich
  automatisch.
- **[ADD] OpenCode/Pi-Startoptionen in den Settings editierbar.** Die OpenCode- und
  Pi-Kommandozeilen nehmen jetzt volle Argumente auf (z. B.
  `opencode --model glm-5.2:cloud`) und sind unter **Settings (Shift+F8) → Paths**
  („OpenCode Command" / „Pi Command") editierbar sowie über
  `pty.opencode_command` / `pty.pi_command` in der `config.yaml`. Parsing via
  `shlex` mit Fallback auf das nackte Binary bei leerer/ungültiger Eingabe.

### Changed

- **[CHG] Settings von F8 auf Shift+F8 verschoben**, damit `F8` den Backend-Wechsel
  antreibt (bewährtes F-Taste-+-Modifier-Muster wie Shift+F2/Shift+F9).
- **[CHG] Claude-Model-Auswahl auf Fable/Opus/Sonnet/Haiku** (+ CLI-Default)
  erneuert. Die Optionen bilden die CLI-`--model`-Aliase ab und zeigen immer auf
  die neueste Version der jeweiligen Stufe — bewusst ohne feste Versionsnummer im
  Label, da diese ohne CLI-/API-Abfrage nicht zuverlässig ermittelbar ist.

### Removed

- **[CHG] Remote Control entfernt** aus dem Claude-Startup-Dialog, dem
  `--remote-control`-Flag-Pfad und der Config (`claude.remote_control` existiert
  nicht mehr). Bestehende `config.yaml`-Dateien laden weiterhin — der unbekannte
  Key wird ignoriert.

## Version 1.3.0 (11.07.2026)

### Added

- **[ADD] Startup-Intro „Cyberpunk Glitch & Scanline Reveal".** Beim App-Start
  erscheint jetzt ein „AI WORKBENCH"-Block-Logo, das zunächst geglitcht aufflackert
  (zufällige Zeilen-Offsets, korrumpierte Zeichen aus `@ # $ % & ░ ▒ ▓ █`), dann von
  einer hellen Cyan-Scanline von oben nach unten „repariert" wird und schließlich in
  den Branding-Farben stabilisiert — eine ~4,5 s lange Enthüllung (Glitch 0,9 s +
  Sweep 2,4 s + Stabilisierung 1,2 s). Rein zeitgesteuert über `Instant::elapsed()`
  (keine neue Dependency; der Glitch-Zufall stammt aus einem winzigen inline-
  xorshift-PRNG). Umgesetzt als neues Modul `src/ui/intro.rs` mit `IntroState`,
  gerendert als oberstes Vollbild-Overlay in `drawing.rs`, während Panes/PTYs
  dahinter unverändert starten — der 16-ms-Render-Loop liefert die Frames ohne
  zusätzliche Tick-Infrastruktur. Beliebige Taste oder Klick überspringt sofort
  (Skip-Hooks in `keyboard/mod.rs` und `mouse.rs`); Auto-Dismiss nach Ablauf via
  `IntroState::tick()` im Event-Loop. Abschaltbar über neues Config-Feld
  `ui.intro_animation: bool` (Default `true`, rückwärtskompatibel via
  `#[serde(default = "default_true")]`). Kleine Terminals (< 70 Spalten) fallen auf
  einen kompakten gestylten Schriftzug zurück. 8 neue Unit-Tests (Phasen-Grenzen,
  PRNG-Determinismus, Banner-Breite, Render-Smoke-Test über mehrere Größen inkl. 1×1).

## Version 1.0.2 (11.07.2026)

### Fixed

- **[FIX] Init-Wizard zerschoss das TUI-Layout (Terminal-Buffer-Korruption).**
  Beim First-Run-Wizard erschienen überlappende Geister-Inhalte mehrerer
  Wizard-Schritte plus Fremdzeilen (`[Update] Platform: …`, `[Update] GitHub
  version: …`, `[Update] Already up-to-date`), sodass das Fenster „viel zu groß und
  deplatziert" wirkte. Ursache war nicht die Wizard-Geometrie, sondern der
  Update-Check: er lief in einem Hintergrund-Thread und schrieb unter
  `#[cfg(debug_assertions)]` per `eprintln!` direkt auf stderr — dasselbe Terminal,
  das Ratatui im Alternate-Screen zeichnet. Diese Out-of-Band-Writes
  desynchronisierten Ratatuis Diff-Buffer. Alle Diagnose-Ausgaben in
  `check_for_update_with_version` wandern jetzt über `log_update()` ausschließlich
  in die Log-Datei (`~/Library/Caches/ai-workbench/update.log`). Zusätzlich wurden
  die sieben `eprintln!`-Fehlerausgaben in `src/app/file_ops.rs` (Datei-I/O,
  Config-Speichern) auf denselben Log-Sink umgestellt, um dieselbe
  Korruptionsklasse künftig auszuschließen.

## Version 1.0.1 (10.07.2026)

### Fixed

- **[SECURITY] Typst PDF export: template injection + path traversal.** Untrusted
  markdown link/image URLs were interpolated into Typst string literals without
  escaping `"`, and fenced code was wrapped in fixed ` ``` ` fences — a crafted
  `.md` file could break out and inject arbitrary Typst code, which (via an
  unsanitized `World::file()`) could read arbitrary local files into the exported
  PDF. Now all URLs pass through a `typst_str_escape()` boundary, code fences are
  sized dynamically, language tags are whitelisted, and `World::file()` enforces a
  canonicalized `starts_with` path-traversal guard. Six regression tests added.
- **File operations now surface errors.** Creating, renaming, and deleting files
  in the browser previously swallowed I/O errors silently (`let _ = ...`);
  failures (permission denied, name collision, disk full) now show a footer flash
  instead of appearing to do nothing.

### Changed

- Documented the deferred self-update signing work (re-confirmed by the
  10.07.2026 audit) in `SECURITY-NOTES.md`; corrected the stale `App` field-count
  note in `CLAUDE.md` (≈165 → ~65) and removed the dead `sync_terminals_initial()`.

## Version 1.0.0 (10.07.2026)

Initial release of **AI Workbench** — a Rust/Ratatui TUI multiplexer that drives
one of several AI coding-agent CLIs in its primary pane, alongside a file
browser, preview, LazyGit, and a system terminal. AI Workbench is a
multi-backend evolution of `claude-workbench`.

### Added

- **Selectable AI backend via a positional launch argument.** Start the primary
  pane with the AI agent of your choice:
  - `ai-workbench claude` — Anthropic Claude Code CLI (full permission / model /
    effort / session / worktree / remote-control flags)
  - `ai-workbench opencode` — OpenCode CLI
  - `ai-workbench pi` — Pi CLI

  The backend name is case-insensitive (`Claude`, `OpenCode`, `Pi` all work). An
  unknown value fails fast with a clear message and a non-zero exit code.
- **Backend is remembered across runs.** The chosen backend is persisted to
  `~/.config/ai-workbench/session.yaml`; launching `ai-workbench` with no
  argument resumes the last-used backend (default on first run: `claude`). An
  explicit argument always overrides the remembered value.
- **Per-backend command configuration.** New `pty.opencode_command` and
  `pty.pi_command` config keys sit alongside `pty.claude_command`; each defaults
  to its CLI binary so the AI pane runs out of the box.
- **Dynamic pane labelling.** The AI pane title and the footer `F4` hotkey label
  reflect the active backend (`Claude Code` / `OpenCode` / `Pi`).
- **Claude-only dialogs are backend-aware.** The permission-mode dialog and the
  startup-prefix dialog are Claude-specific and are suppressed in OpenCode / Pi
  mode — those backends start directly.
- **Onboarding wizard covers all backends.** The first-run wizard checks the
  availability of `claude`, `opencode`, and `pi`, lets you edit each CLI path,
  and pick the default backend (keys `1` / `2` / `3`). The choice is persisted.

### Changed

- Rebranded from `claude-workbench` to `ai-workbench` throughout: crate/binary
  name, self-update repository (`eqms/ai-workbench`), config directory
  (`~/.config/ai-workbench/`), update-log cache path, Homebrew tap
  (`eqms/homebrew-ai-workbench`), and installer scripts.

### Inherited

All existing claude-workbench capabilities are retained unchanged: file browser
with git-status colouring, syntax-highlighted preview, character-level mouse
selection with clipboard integration, PTY auto-restart, directory sync across
panes, scrollback, Markdown/PDF/browser preview, the 5-stage clipboard fallback
chain, remote (SSH) escape-transfer for export/preview, and self-update from
GitHub Releases.
