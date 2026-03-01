# DvoraQ

A native Windows tray application that remaps QWERTY key positions to Dvorak output while preserving standard QWERTY shortcuts when Ctrl, Alt, or Win is held.

Built in Rust as a lightweight, dependency-free replacement for AutoHotkey scripts.

## LLMs

Please note that this was built with the assistance of LLMs, including documentation. I don't know rust, and was curious to see how it could be used for this use case. It works very well for me but I cannot speak to its correctness.

## Background

Windows does not have a built-in keyboard layout that combines Dvorak typing with QWERTY shortcuts. macOS has "Dvorak - QWERTY ⌘" for this purpose, but no Windows equivalent exists.

Additionally, simply setting a Dvorak layout in Windows does not reliably propagate to all applications — notably Microsoft Office apps and Remote Desktop (RDP) sessions can ignore or override the layout setting.

### Why this approach

DvoraQ uses a low-level keyboard hook (`WH_KEYBOARD_LL`) to intercept keystrokes below the application layer. This means:

- **Universal compatibility**: Works in all applications including Office, RDP sessions, and elevated windows
- **Invisible to applications**: Apps receive already-remapped input, so there are no compatibility issues
- **Reliable**: Cannot be overridden by application-specific keyboard settings

**Note on elevated windows**: To work reliably with elevated (UAC) windows, DvoraQ must be run as administrator. Windows silently bypasses non-elevated hooks when an elevated window is in focus. Run the app by right-clicking `dvoraq.exe` and selecting "Run as administrator" if you need this functionality.

## Features

- Remaps QWERTY keys to Dvorak at the virtual-key level
- Preserves QWERTY shortcuts when Ctrl, Alt, or Win modifiers are held
- Recovers automatically from lock/unlock and other secure-desktop transitions that can desync modifier state
- System tray integration with:
  - Left-click to toggle remapping on/off
  - Right-click menu for toggle and quit
  - Visual state indicator (bright white when active, semi-transparent when inactive)
- Single native binary with no runtime dependencies
- Small footprint (about 240KB release binary on x64 as of v0.1.0)

## Quick Start

1. Download the latest release from the [Releases](../../releases) page
2. Extract the archive
3. Run `dvoraq.exe`
4. Look for the keyboard icon in your system tray
5. Click the icon to toggle remapping on/off
6. Right-click for menu options

**Note**: Tray icons are embedded into `dvoraq.exe` at build time.

**For elevated windows**: To use DvoraQ with elevated (UAC) applications, right-click `dvoraq.exe` and select "Run as administrator".

## Requirements

- Windows 10 or Windows 11

**Optional**: Administrator privileges (only needed for elevated windows)

## Usage

### Tray behavior

- **Left-click** tray icon: toggle remapping on or off
- **Right-click** tray icon: open menu with:
  - Enable/Disable remapping (state-aware label)
  - Quit

Icon states:

- Active: bright white keyboard icon
- Inactive: semi-transparent white keyboard icon (blends with taskbar color)

### Keyboard shortcuts

All standard QWERTY shortcuts work when Ctrl, Alt, or Win is held:

- `Ctrl+C`, `Ctrl+V`, `Ctrl+Z`, etc. use QWERTY positions
- `Alt+Tab`, `Win+E`, etc. use QWERTY positions
- Normal typing without modifiers produces Dvorak output

### Autostart (optional)

To start DvoraQ at login:

1. Press `Win+R`
2. Type `shell:startup` and press Enter
3. Create a shortcut to `dvoraq.exe` in that folder

**Note for elevated usage**: Startup-folder shortcuts run non-elevated. If you need DvoraQ to work in elevated (UAC) windows at login, use Task Scheduler with **Run with highest privileges**.

## Remapping table

Keys not listed are unchanged.

| QWERTY key | Dvorak output |
| --- | --- |
| `-` | `[` |
| `=` | `]` |
| `q` | `'` |
| `w` | `,` |
| `e` | `.` |
| `r` | `p` |
| `t` | `y` |
| `y` | `f` |
| `u` | `g` |
| `i` | `c` |
| `o` | `r` |
| `p` | `l` |
| `[` | `/` |
| `]` | `=` |
| `s` | `o` |
| `d` | `e` |
| `f` | `u` |
| `g` | `i` |
| `h` | `d` |
| `j` | `h` |
| `k` | `t` |
| `l` | `n` |
| `;` | `s` |
| `'` | `-` |
| `z` | `;` |
| `x` | `q` |
| `c` | `j` |
| `v` | `k` |
| `b` | `x` |
| `n` | `b` |
| `,` | `w` |
| `.` | `v` |
| `/` | `z` |

## Troubleshooting

### No tray icon appears

- Check if process is running: `Get-Process dvoraq`
- Relaunch the app

### Remapping not working in elevated apps

- Close DvoraQ, then right-click `dvoraq.exe` and select "Run as administrator"

### Shortcuts remap unexpectedly

- Verify Ctrl/Alt/Win is physically held before pressing the key

### Hook stops after crash or forced close

- Relaunch `dvoraq.exe`

### Remapping stops while app is still running

- Windows can silently remove a low-level keyboard hook in rare timeout cases
- Relaunch `dvoraq.exe` to restore hook registration

### Remapping stops after lock/unlock or UAC transition

- Use the latest build; DvoraQ now clears stale modifier state on session change events
- If behavior still reproduces, relaunch and capture internal logs for diagnosis

### Collect debug logs for issue reports (optional)

- Run with internal logs enabled: `cargo run --release --features internal-logs`
- Capture `OutputDebugString` output with a tool such as DebugView
- Include relevant `[DvoraQ]` lines when filing a bug report

---

## For Developers

- Contribution workflow: [CONTRIBUTING.md](CONTRIBUTING.md)
- Development setup, build/test, and validation: [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md)
- Release process and versioning: [docs/RELEASE.md](docs/RELEASE.md)

---

## Releases

Download packaged builds from the [Releases](../../releases) page.

Maintainer release process is documented in [docs/RELEASE.md](docs/RELEASE.md).

## License

See [LICENSE](LICENSE) file for details.
