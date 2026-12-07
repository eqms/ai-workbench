# AI Workbench

<p align="center">
  <img src="docs/ai_workbench.png" alt="AI Workbench - Rust-based TUI Multiplexer for AI-Assisted Development" width="800">
</p>

**[English](#english) | [Deutsch](#deutsch)**

---

<a name="english"></a>
## English

A Rust-based TUI (Terminal User Interface) multiplexer designed for AI-assisted development workflows. Provides an integrated development environment with file browser, syntax-highlighted preview pane, and multiple embedded PTY terminals.

The primary (AI) pane is **backend-selectable**. Starting `ai-workbench` opens a CLI chooser for Claude Code, Codex, Antigravity, OpenCode, Pi and the Ollama variants; a positional argument remains available for scripted launches. Tick **Remember choice** (Space) in the chooser to skip it from then on and resume the last-used CLI directly; *Settings → General → Ask for AI CLI at Startup* brings it back. With *Show Claude Start Dialog* switched off as well, Claude starts immediately with its last confirmed permission, model and effort. Every other pane stays identical.

![License](https://img.shields.io/badge/license-MIT-blue.svg)
![Rust](https://img.shields.io/badge/rust-1.70+-orange.svg)
![Platforms](https://img.shields.io/badge/platforms-Linux%20|%20macOS%20|%20Windows-green.svg)

### Built for Speed. Stripped to the Essentials.

I love efficient coding, but I grew tired of bloated IDEs. Visual Studio Code felt too heavy, and other tools often came with baggage I simply didn't need for my daily workflow. What I truly wanted was an environment as fast as my thought process — built on the stability of Rust and bringing the power of Claude directly into the shell.

Over the 2025/2026 New Year, I turned that vision into reality: **AI Workbench**.

It's not a traditional IDE; it's a high-performance TUI (Terminal User Interface). Built on the Fish shell and Rust, it seamlessly integrates tools like `lazy-git` and provides everything you need for a frictionless workflow — from an intelligent file browser and live Markdown rendering to direct Claude integration.

No overhead. Maximum performance. Built by a developer, for developers.

#### Why Start Fresh?

- **The Problem:** Modern IDEs have become bloated, filled with features that distract rather than help.
- **The Search:** After testing alternatives like Zed or Google IDX, they lacked the "Shell-First" philosophy I crave.
- **The Goal:** Create a portable, lightning-fast solution that feels like a natural extension of the terminal.

#### The Technical Foundation

- **Rust:** Chosen for uncompromising performance, safety, and stability.
- **Fish Shell (4.x):** The core for a modern, user-friendly command-line experience.
- **Claude Integration:** Deep integration of Claude (e.g., via Claude Code) for AI-assisted development without leaving the terminal.
- **Automation:** Hosted on GitHub with automated release workflows (compiling) and integrated self-update logic.

### Features

| Pane | Key | Description |
|------|-----|-------------|
| **File Browser** | F1 | Navigate directories, git status integration, file operations (F9), toggle visibility |
| **Preview** | F2 | Syntax highlighting (500+ languages), Markdown rendering, built-in editor |
| **AI Agent** | F4 | Embedded AI CLI — Claude Code, Codex, Antigravity, OpenCode, or Pi (selected at launch) |
| **LazyGit** | F5 | Integrated Git TUI (restarts in current directory) |
| **Terminal** | F6 | General-purpose shell (syncs to current directory) |

### AI Backends

AI Workbench drives one AI coding agent in its primary pane, chosen with a positional launch argument:

```bash
ai-workbench claude            # Anthropic Claude Code CLI (default)
ai-workbench opencode          # OpenCode CLI
ai-workbench pi                # Pi CLI
ai-workbench codex             # OpenAI Codex CLI
ai-workbench antigravity       # Google Antigravity CLI (agy)
ai-workbench ollama-opencode   # OpenCode via Ollama launch
ai-workbench ollama-pi         # Pi via Ollama launch
```

- The backend name is case-insensitive; an unknown value exits with an error.
- Without an argument, a startup menu opens with the last-used backend highlighted. The AI process is spawned only after confirmation.
- After selection, each CLI gets a wide, sectioned welcome screen. `Tab` changes section, arrow keys change the active option, and model/agent fields accept direct input. The available sections reflect the CLI: Codex sandbox/approval/search, OpenCode session/interface/approval, Pi session/thinking/tools/network, and Antigravity mode/model/agent/effort/session.
- **Switch the backend at runtime with `F8`** — the same menu lists all backends, respawns the AI pane on switch, and persists the choice. (`Shift+F8` opens Settings.)
- Each backend's command is configurable in **Settings (Shift+F8) → Paths** and `config.yaml`, including `pty.antigravity_command` (default `agy`):
  ```yaml
  pty:
    opencode_command: ["opencode", "--model", "glm-5.2:cloud"]
    pi_command: ["pi"]
    codex_command: ["codex", "-s", "workspace-write"]
    antigravity_command: ["agy"]
    ollama_opencode_command: ["ollama", "launch", "opencode", "--model", "kimi-k2.7-code:cloud"]
    ollama_pi_command: ["ollama", "launch", "pi", "--model", "qwen3.5:cloud"]
  ```
- Startup selections affect only the current invocation; configured command arguments remain authoritative. Dangerous no-approval options are highlighted in red.
- The first-run wizard checks all five primary CLIs, lets you set each path, and pick the suggested backend.

**Highlights:**
- Full PTY emulation with 256-color support and configurable scrollback (`pty.scrollback_lines`, default 1000)
- **Reader view (Shift+F4, `Ctrl+B o` in the Terminal)** - opens the content of the AI pane or the Terminal pane as a readable page in the browser: Claude Code sessions as rendered Markdown with collapsed tool calls, terminal scrollback as command/output blocks, a timestamp on every message and command, a selection dialog that exports everything or chosen turns/commands grouped by directory and git branch (with a time filter), a copy button on every block, and four themes plus text size that are remembered and also apply to the `o` preview of Markdown and source files
- **Copy button (Ctrl+F4, `Ctrl+B y` in the Terminal)** - a `Copy` button in the top border of the AI pane, the Terminal and the preview opens a selection dialog and puts plain text on the clipboard: chosen turns or commands (in the AI pane only the code by default: code blocks of the answers, commands and code written by tool calls), or in the preview the marked block, the visible lines, the whole file or a line range
- Search & Replace (MC Edit style) with regex support
- **Clickable inner apps** - the mouse reaches Claude Code and lazygit (buttons, panels, "Jump to bottom")
- **Character-level mouse selection** - click and drag to select text, auto-copies to clipboard
- Keyboard selection mode (Ctrl+S) with intelligent filtering
- Drag & Drop files into terminals
- Git remote change detection with pull prompts
- Claude fullscreen mode when all panes hidden (F1/F2/F5/F6 toggles)
- **Interactive pane resizing** - drag pane borders with mouse
- **Horizontal scrolling** - in Preview and Edit mode for long lines
- **F9 Copy Output** - in the Terminal pane copies the whole last command block from the full scrollback; in Claude/LazyGit copies the last N visible lines (configurable, default 50)
- **Self-update** - automatic update check from GitHub Releases
- **App Dropdown** - auto-detect installed browsers/editors in Settings (macOS + Linux)
- **Ctrl+X Markdown Export** - export as Markdown copy or PDF (native Typst engine, no external tools needed)
- **Settings text fields support cursor navigation** — `←/→`, `Home`/`End`, `Delete`, `Backspace`, and `Ctrl+V` / `Cmd+V` paste in Shift+F8 input fields
- **Browser pages over SSH** - on a remote host, `o` previews, reader-view pages and exports are served on the server's `127.0.0.1:8765`; forward the port once (`ssh -L 8765:127.0.0.1:8765`, or Termius port forwarding) and open the address from the footer in your local browser
- **Image paste over SSH** - paste a screenshot Base64-encoded (iTerm2 offers it for an image in the clipboard) and the workbench stores it on the remote host and hands the agent the file path; no tunnel or helper
- **Shortcut check** - `ai-workbench --shortcut-diag` and the end of the F12 help list keys a terminal host (Herdr) takes for itself, so a workbench shortcut that silently does nothing is found instead of guessed; the setup wizard recommends Herdr and shows the collisions
- **Agent status for terminal hosts** - Herdr and other hosts that speak the program status protocol (OSC 7501) list the agent in the AI pane, with its working / blocked / idle state
- Mouse and keyboard navigation throughout — every dialog and menu (backend menu, startup options, Settings, file menu, fuzzy finder, setup wizard, input dialogs) is clickable

### Quick Start

```bash
# Install via Homebrew (macOS / Linux)
brew install eqms/ai-workbench/ai-workbench

# Or use the installer script
curl -fsSL https://raw.githubusercontent.com/eqms/ai-workbench/main/scripts/install.sh | bash

# Or build from source
git clone https://github.com/eqms/ai-workbench.git
cd ai-workbench && cargo build --release
./target/release/ai-workbench
```

**See [INSTALL.md](INSTALL.md) for detailed platform-specific installation instructions.**

### Essential Shortcuts

| Key | Action |
|-----|--------|
| F1-F6 | Switch between panes |
| F9 | File menu in File Browser / **Copy last command block** (Terminal) or **last N lines** (Claude, LazyGit) to clipboard |
| F12 | Help (full shortcut reference) |
| Ctrl+P | Fuzzy file finder |
| Ctrl+Q | Quit |
| E | Edit file (in Preview) |
| Ctrl+X | Export Markdown/PDF (format chooser) |
| Shift+F2 | Open in External Editor (context-aware) |
| Shift+F4 | Reader view: pane content as a readable page in the browser (AI and Terminal pane; `Ctrl+B o` in the Terminal) |
| Ctrl+F4 | Copy dialog, same as the **Copy** button in the pane's top border: plain text to the clipboard (AI pane, Terminal, Preview; `Ctrl+B y` in the Terminal) |
| Ctrl+S | Selection mode (in Terminal/Preview) |
| Ctrl+C | Copy selection to System Clipboard |
| F11 | Universal Paste — inject system clipboard into active pane (XRDP / broken bracketed-paste workaround) |
| Right-click | Paste from system clipboard into pane under cursor (mirrors Kitty's `mouse_map right press paste`) |

**See [USAGE.md](USAGE.md) for complete keyboard shortcuts and detailed usage guide.**

Printable cheatsheet (A4 landscape, two pages): [English](docs/cheatsheet/ai-workbench-cheatsheet-en.pdf) · [Deutsch](docs/cheatsheet/ai-workbench-cheatsheet-de.pdf)

### What's New

AI Workbench is versioned from **v1.0.0** onward. For the full, up-to-date changelog — including the latest release — see **[RELEASE_NOTES.md](RELEASE_NOTES.md)**.

### Configuration

Configuration files are loaded in priority order:
1. `./config.yaml` (project-local, highest priority — only after a one-time `ai-workbench --trust-local-config`)
2. `~/.config/ai-workbench/config.yaml` (user config)

`ai-workbench --config <file>` loads an explicitly named file instead (read-only: Settings still save to the user config).

```yaml
terminal:
  shell_path: "/opt/homebrew/bin/fish"
  shell_args: ["-l"]

ui:
  theme: "default"
  intro_animation: true   # startup Glitch & Scanline Reveal intro (false to skip)

layout:
  claude_height_percent: 40
  file_browser_width_percent: 20
  preview_width_percent: 50
  right_panel_width_percent: 30

file_browser:
  show_hidden: false
  show_file_info: true
  date_format: "%d.%m.%Y %H:%M:%S"
  auto_refresh_ms: 2000
  double_click_ms: 300    # double-click window in the file browser

git:
  check_on_startup: false # fetch the launch directory once and offer a pull when behind
  auto_fetch: false       # fetch every repository the file browser enters (only for trees you control)

# Optional: Claude startup prefixes and remote control
claude:
  remote_control: false  # Auto-show QR code for remote access after start
  startup_prefixes:
    - name: "Code Review"
      prefix: "/review"
      description: "Review code changes"

# Document export settings (PDF uses native Typst, no external tools needed)
document:
  company:
    name: "My Company"                    # Shown in PDF footer and author
    footer_text: "Generated by {company_name}"
  fonts:
    body: "Calibri, -apple-system, sans-serif"
  colors:
    table_header_bg: "#D5E8F0"
  pdf:
    page_size: "A4"
    margin: "2.5cm"          # uniform fallback for all sides
    # Optional per-side overrides (empty → use `margin`):
    margin_top: ""
    margin_right: ""
    margin_bottom: ""
    margin_left: ""
  # Reader view (Shift+F4): text size and theme of the page
  reader:
    font_size: "17px"        # any CSS length: px, pt, em, rem, %
    theme: "auto"            # auto (follows the system), light, dark, sepia
```

> **Page margins** are editable in the TUI under **F8 → Document**. `Page Margin
> (all sides)` sets a uniform margin; the four `Margin Top/Right/Bottom/Left`
> fields override individual sides (leave empty to inherit the uniform value).
> Narrower left/right margins give wide tables more room.

### Tech Stack

- **[Ratatui](https://github.com/ratatui/ratatui)** - TUI framework
- **[Crossterm](https://github.com/crossterm-rs/crossterm)** - Terminal handling
- **[portable-pty](https://github.com/wez/wezterm)** - PTY management
- **[vt100](https://github.com/doy/vt100-rust)** - Terminal emulation
- **[syntect](https://github.com/trishume/syntect)** - Syntax highlighting
- **[Typst](https://github.com/typst/typst)** - Native PDF generation (pure Rust, no external binaries)
- **[tui-textarea](https://github.com/rhysd/tui-textarea)** - Text editor widget
- **[tui-markdown](https://github.com/joshka/tui-markdown)** - Markdown rendering

### License

MIT License - Copyright (c) 2025 Martin Schmid

See [LICENSE](LICENSE) for details.

---

<a name="deutsch"></a>
## Deutsch

Ein Rust-basierter TUI (Terminal User Interface) Multiplexer für KI-unterstützte Entwicklungsworkflows. Bietet eine integrierte Entwicklungsumgebung mit Dateibrowser, Syntax-hervorgehobener Vorschau und mehreren eingebetteten PTY-Terminals.

### Gebaut für Geschwindigkeit. Reduziert auf das Wesentliche.

Ich liebe effizientes Programmieren, aber ich hatte genug von aufgeblähten IDEs. Visual Studio Code fühlte sich zu schwer an, und andere Tools brachten oft Ballast mit, den ich für meinen täglichen Workflow schlicht nicht brauchte. Was ich wirklich wollte, war eine Umgebung, die so schnell ist wie mein Denkprozess — aufgebaut auf der Stabilität von Rust und mit der Kraft von Claude direkt in der Shell.

Über Silvester 2025/2026 habe ich diese Vision Wirklichkeit werden lassen: **AI Workbench**.

Es ist keine traditionelle IDE; es ist ein hochperformantes TUI (Terminal User Interface). Aufgebaut auf der Fish Shell und Rust, integriert es nahtlos Werkzeuge wie `lazy-git` und bietet alles, was man für einen reibungslosen Workflow braucht — von einem intelligenten Dateibrowser und Live-Markdown-Rendering bis hin zur direkten Claude-Integration.

Kein Overhead. Maximale Performance. Von einem Entwickler, für Entwickler.

#### Warum von Grund auf neu?

- **Das Problem:** Moderne IDEs sind aufgebläht, vollgestopft mit Features die ablenken statt zu helfen.
- **Die Suche:** Nach dem Testen von Alternativen wie Zed oder Google IDX fehlte ihnen die "Shell-First"-Philosophie, die ich brauche.
- **Das Ziel:** Eine portable, blitzschnelle Lösung schaffen, die sich wie eine natürliche Erweiterung des Terminals anfühlt.

#### Das technische Fundament

- **Rust:** Gewählt für kompromisslose Performance, Sicherheit und Stabilität.
- **Fish Shell (4.x):** Der Kern für ein modernes, benutzerfreundliches Kommandozeilen-Erlebnis.
- **Claude-Integration:** Tiefe Integration von Claude (z.B. via Claude Code) für KI-unterstützte Entwicklung ohne das Terminal zu verlassen.
- **Automatisierung:** Gehostet auf GitHub mit automatisierten Release-Workflows (Kompilierung) und integrierter Selbst-Update-Logik.

### Funktionen

| Bereich | Taste | Beschreibung |
|---------|-------|--------------|
| **Dateibrowser** | F1 | Verzeichnisnavigation, Git-Status-Integration, Dateioperationen (F9), ein-/ausblenden |
| **Vorschau** | F2 | Syntax-Hervorhebung (500+ Sprachen), Markdown-Rendering, Editor |
| **AI-Agent** | F4 | Eingebettetes AI-CLI — Claude Code, Codex, Antigravity, OpenCode oder Pi (beim Start gewählt) |
| **LazyGit** | F5 | Integrierte Git-TUI (startet im aktuellen Verzeichnis neu) |
| **Terminal** | F6 | Allgemeines Shell-Terminal (wechselt ins aktuelle Verzeichnis) |

### AI-Backends

AI Workbench betreibt im primären Panel einen AI-Coding-Agenten, der per Startparameter gewählt wird:

```bash
ai-workbench claude            # Anthropic Claude Code CLI (Standard)
ai-workbench opencode          # OpenCode CLI
ai-workbench pi                # Pi CLI
ai-workbench codex             # OpenAI Codex CLI
ai-workbench antigravity       # Google Antigravity CLI (agy)
ai-workbench ollama-opencode   # OpenCode via Ollama launch
ai-workbench ollama-pi         # Pi via Ollama launch
```

- Der Backend-Name ist case-insensitiv; ein unbekannter Wert beendet mit Fehler.
- Ohne Parameter öffnet sich zuerst die CLI-Auswahl; das zuletzt verwendete Backend ist vorselektiert. Erst nach Bestätigung wird der AI-Prozess gestartet.
- Danach erscheint ein breiter, gegliederter Begrüßungsdialog. `Tab` wechselt die Sektion, die Pfeiltasten ändern die aktive Option und Modell-/Agent-Felder sind direkt editierbar. Die Sektionen bilden die jeweilige CLI ab: Codex Sandbox/Approval/Suche, OpenCode Session/Interface/Approval, Pi Session/Thinking/Tools/Netzwerk sowie Antigravity Modus/Modell/Agent/Effort/Session.
- **Backend-Wechsel zur Laufzeit mit `F8`** nutzt dasselbe Menü, startet den KI-Bereich neu und persistiert die Auswahl. (`Shift+F8` öffnet die Settings.)
- Jedes Backend-Kommando ist in **Settings (Shift+F8) → Paths** konfigurierbar; Antigravity nutzt standardmäßig `pty.antigravity_command: ["agy"]`.
  ```yaml
  pty:
    ollama_opencode_command: ["ollama", "launch", "opencode", "--model", "kimi-k2.7-code:cloud"]
    ollama_pi_command: ["ollama", "launch", "pi", "--model", "qwen3.5:cloud"]
  ```
- Die Startauswahl gilt nur für den aktuellen Aufruf; dauerhaft konfigurierte Kommandoargumente bleiben maßgeblich. Gefährliche Optionen ohne Sicherheitsabfragen sind rot markiert.
- Der Ersteinrichtungs-Assistent prüft alle fünf primären CLIs, lässt jeden Pfad setzen und das vorgeschlagene Backend wählen.

**Highlights:**
- Volle PTY-Emulation mit 256-Farben und einstellbarem Scrollback (`pty.scrollback_lines`, Standard 1000)
- **Leseansicht (Shift+F4, im Terminal `Ctrl+B o`)** - öffnet den Inhalt des KI-Panes oder des Terminal-Panes als lesbare Seite im Browser: Claude-Code-Sitzungen als gerendertes Markdown mit eingeklappten Werkzeugaufrufen, den Terminal-Verlauf als Blöcke aus Befehl und Ausgabe, ein Zeitstempel an jeder Nachricht und jedem Befehl, ein Auswahldialog, der alles oder gezielt Wechsel/Befehle exportiert, gruppiert nach Verzeichnis und Git-Branch (mit Zeitfilter), eine Copy-Schaltfläche an jedem Block sowie vier Themes und Schriftgröße, die gespeichert werden und auch für die `o`-Vorschau von Markdown- und Quelltextdateien gelten
- **Copy-Knopf (Ctrl+F4, im Terminal `Ctrl+B y`)** - ein `Copy`-Knopf oben rechts im Rahmen von KI-Pane, Terminal und Vorschau öffnet einen Auswahldialog und legt reinen Text in die Zwischenablage: gewählte Turns oder Befehle (im KI-Pane standardmäßig nur der Code: Code-Blöcke der Antworten, Befehle und geschriebener Code der Werkzeugaufrufe), in der Vorschau die Markierung, die sichtbaren Zeilen, die ganze Datei oder einen Zeilenbereich
- Suchen & Ersetzen (MC Edit Stil) mit Regex-Unterstützung
- **Zeichenweise Mausauswahl** - Klicken und Ziehen zum Markieren, kopiert automatisch ins Clipboard
- Tastatur-Auswahlmodus (Ctrl+S) mit intelligentem Filtering
- Drag & Drop von Dateien in Terminals
- Git Remote-Änderungserkennung mit Pull-Aufforderung
- Claude Vollbildmodus wenn alle Bereiche ausgeblendet (F1/F2/F5/F6 Umschaltung)
- **Interaktives Pane-Resizing** - Bereichsgrenzen per Maus ziehen
- **Horizontales Scrollen** - in Vorschau und Editor für lange Zeilen
- **F9 Ausgabe kopieren** - im Terminal-Bereich kopiert den ganzen letzten Kommando-Block aus dem vollen Scrollback; in Claude/LazyGit die letzten N sichtbaren Zeilen (konfigurierbar, Standard 50)
- **Selbst-Update** - automatische Update-Prüfung von GitHub Releases
- **App-Dropdown** - automatische Erkennung installierter Browser/Editoren in Settings (macOS + Linux)
- **Ctrl+X Markdown-Export** - Export als Markdown-Kopie oder PDF (native Typst-Engine, keine externen Tools nötig)
- **Einstellungs-Textfelder mit Cursor-Navigation** — `←/→`, `Home`/`End`, `Delete`, `Backspace` und `Ctrl+V` / `Cmd+V` Einfügen in Shift+F8-Eingabefeldern
- **Browser-Seiten über SSH** - auf einem Server stellt die Workbench Vorschauen mit `o`, Seiten der Leseansicht und Exporte auf `127.0.0.1:8765` des Servers bereit; den Port einmal weiterleiten (`ssh -L 8765:127.0.0.1:8765` oder Port Forwarding in Termius) und die Adresse aus der Fußzeile im lokalen Browser öffnen
- **Bild einfügen über SSH** - einen Screenshot Base64-codiert einfügen (iTerm2 bietet das für ein Bild in der Zwischenablage an); die Workbench legt ihn auf dem Server ab und übergibt dem Agenten den Dateipfad, ohne Tunnel oder Hilfsprogramm
- **Tastenkürzel-Prüfung** - `ai-workbench --shortcut-diag` und das Ende der F12-Hilfe listen Tasten auf, die ein Terminal-Host (Herdr) für sich beansprucht; ein stumm wirkungsloses Workbench-Kürzel wird so gefunden statt erraten. Der Einrichtungsassistent empfiehlt Herdr und zeigt die Kollisionen
- **Agent-Status für Terminal-Hosts** - Herdr und andere Hosts, die das Program-Status-Protokoll (OSC 7501) sprechen, führen den Agenten im AI-Bereich in ihrer Agent-Liste, mit Zustand Arbeitet / Blockiert / Leerlauf
- Maus- und Tastaturnavigation durchgehend — jeder Dialog und jedes Menü (Backend-Menü, Startoptionen, Einstellungen, Dateimenü, Fuzzy-Finder, Einrichtungsassistent, Eingabedialoge) ist anklickbar

### Schnellstart

```bash
# Installation via Homebrew (macOS / Linux)
brew install eqms/ai-workbench/ai-workbench

# Oder Installer-Skript verwenden
curl -fsSL https://raw.githubusercontent.com/eqms/ai-workbench/main/scripts/install.sh | bash

# Oder aus Quellcode bauen
git clone https://github.com/eqms/ai-workbench.git
cd ai-workbench && cargo build --release
./target/release/ai-workbench
```

**Siehe [INSTALL.md](INSTALL.md) für detaillierte plattformspezifische Installationsanleitungen.**

### Wichtige Tastenkürzel

| Taste | Aktion |
|-------|--------|
| F1-F6 | Zwischen Bereichen wechseln |
| F9 | Datei-Menü im Dateibrowser / **Letzten Kommando-Block kopieren** (Terminal) bzw. **letzte N Zeilen** (Claude, LazyGit) ins Clipboard |
| F12 | Hilfe (vollständige Shortcut-Referenz) |
| Ctrl+P | Fuzzy-Dateisuche |
| Ctrl+Q | Beenden |
| E | Datei bearbeiten (in Vorschau) |
| Ctrl+X | Markdown/PDF exportieren (Format-Auswahl) |
| Shift+F2 | In externem Editor öffnen (kontextabhängig) |
| Shift+F4 | Leseansicht: Pane-Inhalt als lesbare Seite im Browser (KI- und Terminal-Pane; im Terminal `Ctrl+B o`) |
| Ctrl+F4 | Kopier-Dialog, wie der **Copy**-Knopf oben rechts im Pane-Rahmen: reiner Text in die Zwischenablage (KI-Pane, Terminal, Vorschau; im Terminal `Ctrl+B y`) |
| Ctrl+S | Auswahlmodus (in Terminal/Vorschau) |
| Ctrl+C | Auswahl in System-Clipboard kopieren |
| F11 | Universal Paste — System-Clipboard in aktive Pane einfügen (Workaround für XRDP / defektes Bracketed-Paste-Forwarding) |
| Rechtsklick | Paste aus System-Clipboard in Pane unter dem Cursor (entspricht Kittys `mouse_map right press paste`) |

**Siehe [USAGE.md](USAGE.md) für alle Tastenkürzel und detaillierte Bedienungsanleitung.**

Cheatsheet zum Ausdrucken (A4 quer, zwei Seiten): [Deutsch](docs/cheatsheet/ai-workbench-cheatsheet-de.pdf) · [English](docs/cheatsheet/ai-workbench-cheatsheet-en.pdf)

### Was ist neu

AI Workbench wird ab **v1.0.0** versioniert. Den vollständigen, aktuellen Changelog — inklusive des neuesten Releases — findest du in **[RELEASE_NOTES.md](RELEASE_NOTES.md)**.

### Konfiguration

Konfigurationsdateien werden in Prioritätsreihenfolge geladen:
1. `./config.yaml` (projektlokal, höchste Priorität — erst nach einmaligem `ai-workbench --trust-local-config`)
2. `~/.config/ai-workbench/config.yaml` (Benutzerkonfiguration)

`ai-workbench --config <datei>` lädt stattdessen eine explizit benannte Datei (nur lesend: Einstellungen speichern weiterhin in die Benutzerkonfiguration).

```yaml
terminal:
  shell_path: "/opt/homebrew/bin/fish"
  shell_args: ["-l"]

ui:
  theme: "default"
  intro_animation: true   # startup Glitch & Scanline Reveal intro (false to skip)

layout:
  claude_height_percent: 40
  file_browser_width_percent: 20
  preview_width_percent: 50
  right_panel_width_percent: 30

file_browser:
  show_hidden: false
  show_file_info: true
  date_format: "%d.%m.%Y %H:%M:%S"
  auto_refresh_ms: 2000
  double_click_ms: 300    # double-click window in the file browser

git:
  check_on_startup: false # fetch the launch directory once and offer a pull when behind
  auto_fetch: false       # fetch every repository the file browser enters (only for trees you control)

# Optional: Claude Startup-Präfixe und Remote Control
claude:
  remote_control: false  # QR-Code für Remote-Zugriff automatisch anzeigen
  startup_prefixes:
    - name: "Code Review"
      prefix: "/review"
      description: "Code-Änderungen überprüfen"
```

### Technologie-Stack

- **[Ratatui](https://github.com/ratatui/ratatui)** - TUI-Framework
- **[Crossterm](https://github.com/crossterm-rs/crossterm)** - Terminal-Handhabung
- **[portable-pty](https://github.com/wez/wezterm)** - PTY-Verwaltung
- **[vt100](https://github.com/doy/vt100-rust)** - Terminal-Emulation
- **[syntect](https://github.com/trishume/syntect)** - Syntax-Hervorhebung
- **[tui-textarea](https://github.com/rhysd/tui-textarea)** - Texteditor-Widget
- **[tui-markdown](https://github.com/joshka/tui-markdown)** - Markdown-Rendering

### Lizenz

MIT-Lizenz - Copyright (c) 2025 Martin Schmid

Siehe [LICENSE](LICENSE) für Details.
