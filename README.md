<div align="center">

# A E T H E R

### A desktop, reimagined as an ecosystem.

**A cohesive, deeply customisable Linux desktop experience built around Hyprland, Quickshell, native system integration, and a suite of purpose-built applications.**

[![Platform](https://img.shields.io/badge/platform-Linux-111827?style=for-the-badge&logo=linux&logoColor=white)](https://www.linux.org/)
[![Window Manager](https://img.shields.io/badge/compositor-Hyprland-7C3AED?style=for-the-badge)](https://hypr.land/)
[![UI](https://img.shields.io/badge/interface-Quickshell-2563EB?style=for-the-badge)](https://quickshell.org/)
[![Languages](https://img.shields.io/badge/languages-Rust%20%7C%20C%2B%2B%20%7C%20Python%20%7C%20QML-0F766E?style=for-the-badge)](#technology)

**[Explore the project](https://github.com/yggdrAI/Aether) · [Report an issue](https://github.com/yggdrAI/Aether/issues) · [Contribute](#contributing)**

</div>

---

> [!NOTE]
> **Visual preview coming soon.** This README intentionally reserves space for genuine screenshots and demonstrations from a running Aether installation. Replace each marked placeholder with an actual capture before presenting the project as a release-ready showcase. No mock screenshots are being passed off as product footage.

<!-- SCREENSHOT: Add a wide, high-resolution screenshot of the complete Aether desktop here.
     Suggested file: assets/screenshots/aether-desktop.png
     Recommended: 16:9 or 16:10, clean desktop, visible bar/dock/wallpaper. -->

<div align="center">
  <sub>DESKTOP OVERVIEW — SCREENSHOT PLACEHOLDER</sub>
</div>

---

## Contents

- [What is Aether?](#what-is-aether)
- [The Aether philosophy](#the-aether-philosophy)
- [The ecosystem](#the-ecosystem)
  - [Aether Shell](#aether-shell)
  - [Aether Wall](#aether-wall)
  - [Aether Lock](#aether-lock)
  - [Aether Apps](#aether-apps)
  - [Aether Keys](#aether-keys)
  - [Aether Files](#aether-files)
  - [Aether Bars](#aether-bars)
  - [Aether Nexus](#aether-nexus)
  - [Aether Sonora](#aether-sonora)
  - [Aether Omen](#aether-omen)
  - [Aether Capture](#aether-capture)
- [Desktop-wide capabilities](#desktop-wide-capabilities)
- [Privacy and safety](#privacy-and-safety)
- [Architecture](#architecture)
- [Technology](#technology)
- [Requirements and compatibility](#requirements-and-compatibility)
- [Build, test and stage](#build-test-and-stage)
- [Installation status](#installation-status)
- [Project structure](#project-structure)
- [Known limitations](#known-limitations)
- [Roadmap](#roadmap)
- [Contributing](#contributing)
- [Credits and third-party work](#credits-and-third-party-work)
- [License](#license)

---

## What is Aether?

Aether is an integrated Linux desktop ecosystem: a custom desktop shell, a collection of native-feeling applications, system services, visual components, and carefully connected workflows designed to work as one environment.

It is not just a theme, a collection of dotfiles, or a single launcher. Aether brings together the parts people interact with throughout the day — windows, workspaces, the dock, application discovery, settings, wallpapers, shortcuts, files, media, hardware information, notifications, and capture tools — under a shared visual language and a common configuration model.

The project is built around **Hyprland** and **Quickshell**, with components written in **Rust, C++, Python, QML, Lua and shell**. It uses the Linux desktop's existing foundations wherever possible rather than trying to replace the operating system underneath.

The goal is ambitious: make a Linux desktop feel intentional, responsive, coherent and personal — while retaining the openness, control and composability that make Linux powerful.

### A connected desktop, not disconnected utilities

Aether's applications are designed to share context and cooperate:

- The shell, launcher, panels and application windows share a common theme.
- Wallpaper colours can inform translucent surfaces and interface accents.
- The dock and launcher use the same application organisation and personalisation data.
- Aether Keys understands the desktop's configured shortcuts and can help manage conflicts.
- Aether Apps manages installed applications and the entries shown around the desktop.
- Aether Sonora integrates playback and media controls into the shell.
- Aether Omen supplies live hardware information to its own interface and the Control Center.
- Aether Capture exposes recording state in the desktop and can be launched from global shortcuts.

The result is intended to feel like one product rather than a pile of separately themed tools.

<!-- SCREENSHOT: Add a 2x2 gallery:
     assets/screenshots/shell-overview.png
     assets/screenshots/launcher.png
     assets/screenshots/control-center.png
     assets/screenshots/wallpaper-manager.png -->

---

## The Aether philosophy

### 01 — Cohesion

A shared design system, common components, consistent interaction patterns and connected application data. Aether aims for a desktop where each part feels like it belongs.

### 02 — Control

Shortcuts, layouts, motion, colours, glass, wallpapers, dock organisation and application behaviour should be configurable rather than imposed.

### 03 — Native integration

Aether works with the Linux desktop stack: Hyprland, systemd user services, Wayland, Qt, KDE, GTK, PipeWire, D-Bus and standard application entries.

### 04 — Sensible boundaries

Applications should do their job without silently taking over the system. Privileged operations, destructive actions and sensitive changes should be explicit.

### 05 — Performance with purpose

Services should be idle when they have nothing to do, components should be separated where useful, and hardware acceleration should be used thoughtfully. Performance claims should be measured on the target machine rather than assumed.

### 06 — Open foundations

Aether builds on open-source technologies and existing Linux tools. Its own applications and integrations are developed in the open, with third-party work credited under its respective licences.

---

# The ecosystem

Aether currently contains eleven named desktop components. Some are core parts of the desktop experience; others are optional or hardware-specific.

## Aether Shell

**The desktop's central experience.**

Aether Shell is the main Quickshell-based desktop interface. It brings together the status bar, dock, launcher integration, notifications, Control Center, desktop panels, window interactions, motion, glass styling and shared visual components.

### Highlights

- **Transparent status bar** with media information, tray applications, microphone, volume, Wi-Fi, Bluetooth, battery, quick settings, notifications and clock.
- **Context-aware status indicators** for microphone use, notifications, playback and warning states.
- **Interactive dock** with application launching, focusing, window previews, pinning and contextual actions.
- **Dynamic dock behaviour**, including hover reveal and configurable sizing and magnification.
- **Unified Control Center** for desktop controls and system information.
- **Notification centre** with history, grouping, rules and Do Not Disturb controls.
- **Top-centre Island** for transient system activity such as volume, microphone, brightness, media, battery, connectivity and notifications.
- **Immersive mode** that hides desktop chrome while keeping the dock available on demand.
- **Window management enhancements** including floating window controls, snapping, tiling, free layouts, resizing and window switching.
- **Alt+Tab and Super+Tab workflows** for switching between windows and viewing workspaces.
- **Shared motion system** so transitions and animation timing can be adjusted consistently.
- **Dynamic visual styling** with theme-aware colours, translucency, borders, shadows and wallpaper-informed surfaces.
- **Touchpad gestures**, including desktop-wide minimise and restore interactions.
- **Fallback behaviour** using Noctalia if the Aether shell stops or repeatedly fails.

Aether Shell is intended to be the connective layer for the rest of the ecosystem. It is where the separate components become a desktop.

<!-- SCREENSHOT: Status bar and dock.
     Suggested file: assets/screenshots/aether-shell-bar-dock.png -->

<!-- SCREENSHOT: Control Center and notifications.
     Suggested file: assets/screenshots/aether-control-center.png -->

<!-- SCREENSHOT: Window snapping, overview and immersive mode.
     Suggested file: assets/screenshots/aether-window-management.png -->

## Aether Wall

**A wallpaper and desktop appearance studio.**

Aether Wall goes beyond selecting a static background. It manages still images, videos, shader-based live wallpapers, collections, slideshows and scheduling.

### Highlights

- Static image wallpapers: JPG, PNG and WebP.
- Video wallpapers: MP4, WebM, MKV, MOV and GIF.
- Shader-based live wallpapers using GLSL.
- Wallpaper collections and categories.
- Per-display and per-workspace wallpaper selection.
- Slideshows, schedules, random selection and previous/next controls.
- Import and organise wallpapers from the manager or the wallpaper directory.
- Live wallpaper and slideshow toggles.
- Configurable transitions and rendering options.
- Wallpaper-aware styling used by other Aether components.

The wallpaper selection priority supports workspace-and-display-specific settings, display settings, workspace settings and a default fallback.

Aether Wall also provides a route for creating custom live wallpapers: a GLSL fragment shader receives time and resolution information, allowing developers to build animated backgrounds.

**Useful shortcuts**

| Shortcut | Action |
|---|---|
| `Super + Shift + W` | Open wallpaper manager |
| `Super + Ctrl + Shift + W` | Next wallpaper |
| `Super + Alt + W` | Previous wallpaper |
| `Super + Ctrl + W` | Random wallpaper |
| `Super + Shift + L` | Toggle live wallpapers |
| `Super + Ctrl + S` | Toggle slideshows |

<!-- SCREENSHOT: Wallpaper manager with collections and previews.
     Suggested file: assets/screenshots/aether-wall-manager.png -->

<!-- SCREENSHOT: Live shader wallpaper in use.
     Suggested file: assets/screenshots/aether-live-wallpaper.png -->

## Aether Lock

**A dedicated lock-screen experience.**

Aether Lock provides a custom Quickshell lock-screen interface while retaining the system's Hyprlock/PAM authentication foundation.

### Highlights

- Custom lock-screen presentation.
- Wallpaper-aware visual treatment.
- Animated feedback for password entry.
- Password entry handled through the system authentication path.
- Fallback to a plain password field if the custom visual layer fails.
- Hyprlock fallback if the Aether lock program fails.
- Lock-screen settings exposed through the desktop experience.

The visual layer is separate from authentication. Aether does not need to replace the system's PAM configuration to provide a custom lock-screen interface.

<!-- SCREENSHOT: Aether Lock screen.
     Suggested file: assets/screenshots/aether-lock.png -->

## Aether Apps

**An application manager built for the desktop.**

Aether Apps is more than a list of installed programs. It provides an interface for discovering, organising, maintaining and personalising applications across supported package sources.

### Highlights

- Application overview and discovery.
- Installed application management.
- Package updates and update checks.
- Pacman package management.
- AUR workflow support when the required helper is installed.
- Flatpak application support when Flatpak is installed.
- AppImage management.
- Custom application entries.
- Application name and icon personalisation.
- Dock and launcher organisation.
- Startup application management.
- Application storage overview.
- Health and status information.
- Operation history, logs and backups.
- Daily update checks through a systemd user timer.
- On-demand backend activation through a systemd socket.

### Safety model

Aether Apps plans an operation and displays the exact commands before it runs. Package operations are serialised, privileged package commands use polkit, and the application does not collect or store the user's administrator password.

Sensitive system packages — including kernel, boot, graphics-driver and desktop packages — require additional typed confirmation before removal. Core package-manager and system libraries are protected from removal through the application.

Aether Apps also avoids directly editing files under `/usr/share` for personalisation. User-level copies are used for application entries and icons.

<!-- SCREENSHOT: Aether Apps overview.
     Suggested file: assets/screenshots/aether-apps-overview.png -->

<!-- SCREENSHOT: App details, package actions and personalisation.
     Suggested file: assets/screenshots/aether-apps-details.png -->

## Aether Keys

**A shortcut manager that understands your desktop.**

Aether Keys is a keyboard-shortcut discovery and management tool for Hyprland and supported applications.

### Highlights

- Search and browse available shortcuts.
- Search using natural-language descriptions.
- Check whether a key combination is already in use.
- Inspect shortcut conflicts.
- Create and modify desktop shortcuts.
- Manage shortcut profiles.
- View change history.
- Back up and export shortcut configurations.
- Undo personal changes.
- Quick-view interface for looking up shortcuts.
- Application-specific shortcut support for selected applications.

Aether Keys is designed to avoid blindly overwriting the user's existing configuration. It reads the current Hyprland shortcut setup, applies user changes as an additional layer, test-reads the configuration before applying changes and keeps backups so changes can be rolled back.

Wayland intentionally restricts global key observation. Aether Keys captures keys only while its own window is focused; it does not spy on keystrokes in other applications.

**Useful shortcuts**

| Shortcut | Action |
|---|---|
| `Super + K` | Open Aether Keys |
| `Super + Shift + /` | Open quick view |

<!-- SCREENSHOT: Shortcut browser and conflict view.
     Suggested file: assets/screenshots/aether-keys.png -->

## Aether Files

**A custom file-management experience built around Dolphin.**

Aether Files enhances the existing KDE Dolphin file manager rather than shipping a completely separate file manager.

### Highlights

- Custom Qt style for a more cohesive Aether appearance.
- Wallpaper-aware tint, glass, corners and surface styling.
- Aether Glass icon theme and generated glyph assets.
- Customised Dolphin interface layout.
- Sidebar and places configuration.
- Context-menu service actions.
- File comparison integration when Meld is installed.
- Open-in-editor actions when supported editors are installed.
- File tagging through KDE's existing tag system.
- Home-folder indexing through Baloo.
- Settings helpers for Dolphin and related KDE components.

The project keeps Dolphin as the underlying file manager, using Qt/KDE integration points for appearance and behaviour. This preserves the familiar file-management foundation while giving it an Aether-specific presentation.

Some parts are compiled Qt/KDE plugins. They may need rebuilding after significant Qt, KDE or Hyprland updates, depending on the component.

<!-- SCREENSHOT: Dolphin with Aether style and icon theme.
     Suggested file: assets/screenshots/aether-files-dolphin.png -->

<!-- SCREENSHOT: Dolphin context menu and sidebar.
     Suggested file: assets/screenshots/aether-files-context-menu.png -->

## Aether Bars

**Minimal floating window controls for Hyprland.**

Aether Bars is a Hyprland plugin that provides floating minimise, maximise and close controls without reserving a traditional title-bar strip by default.

### Highlights

- Floating window controls in the top-right corner.
- Optional classic title-bar mode.
- Translucent backing with configurable opacity.
- Theme-aware active and inactive colours.
- Hover and close-button colour controls.
- Configurable button height.
- Per-window rules to hide controls or handle applications with their own buttons.
- Configurable vertical offset for applications with taller headers.

Only the button hit areas intercept pointer input; the rest of the top strip can continue to receive application input.

**Important:** Aether Bars is built against a specific Hyprland version. It must be rebuilt when the relevant Hyprland ABI changes. The shell includes a rebuild path and avoids blindly replacing a plugin while it is loaded.

<!-- SCREENSHOT: Floating window controls over a real application.
     Suggested file: assets/screenshots/aether-bars.png -->

## Aether Nexus

**Search, launch, command, automate and ask.**

Aether Nexus is the central launcher and command interface. It is designed to make applications, windows, files, settings, commands and assistant interactions reachable from one keyboard-driven surface.

### Search and navigation

Search can cover:

- Applications and running windows.
- Files and folders.
- Settings and desktop controls.
- Commands and processes.
- Clipboard content and bookmarks.
- Music and plugins.

The launcher can display favourites, recently used applications and the full application collection. It supports application actions such as pinning, favouriting, hiding, renaming, changing icons and uninstalling through the integrated application manager.

### Command modes

| Input | Purpose |
|---|---|
| Ordinary text | Search across available categories |
| `> command` | Run a built-in command, alias, workflow or plugin |
| `$ command` | Prepare a shell command for review and confirmation |
| `? question` | Ask the configured assistant |
| `: emoji` | Search for and copy an emoji |
| `~/` or `/etc/` | Browse a filesystem path |
| `15% of 80` | Calculate |
| `show me what's consuming ram` | Inspect process memory usage |

Built-in command categories include weather, calculations, translation, timers, screenshots, brightness, volume, Bluetooth, Wi-Fi, battery, system information, processes, clipboard, music, workspaces, file opening, documentation, command execution, history and settings.

### AI assistant integration

Aether Nexus can connect to supported providers including:

- Anthropic
- OpenAI-compatible services
- Ollama
- Other services exposing a compatible API

The assistant is intentionally scoped: it generates text and does not independently control the computer. Context is attached by the user through the interface, with a preview of what will be sent. Common secret patterns are redacted, but users should still inspect private attachments before sharing them.

### Commands, workflows and plugins

- User-defined commands and executable scripts.
- Multi-step workflows.
- App, URL, terminal, workspace, profile, command, wait and notification workflow steps.
- Extensible plugin format.
- Plugin-declared permissions for network, files and secrets.
- Optional Bubblewrap sandboxing.
- Timeouts and explicit command execution review.

### Safety

Commands are previewed and require confirmation before execution. Risky commands receive additional explanation, dangerous operations can require typed confirmation, and commands judged destructive to the system or home directory are refused. Administrative commands are handed to a terminal so the system can request credentials without Nexus seeing the password.

<!-- SCREENSHOT: Nexus launcher with search results and details panel.
     Suggested file: assets/screenshots/aether-nexus-launcher.png -->

<!-- SCREENSHOT: Nexus assistant and plugin interface.
     Suggested file: assets/screenshots/aether-nexus-assistant.png -->

## Aether Sonora

**A personal music studio integrated into the desktop.**

Aether Sonora brings local music playback, Spotify control, media keys, lyrics, discovery, audio controls and a dedicated music interface into the Aether environment.

### Highlights

- Dedicated music studio interface.
- Compact mini-player.
- Local music library and playlists.
- Playback queue and media controls.
- Spotify desktop-app control over D-Bus.
- Optional Spotify Web API integration for playlists, saved music, search, devices and queue features.
- Lyrics integration through supported external services.
- Music discovery using MusicBrainz and ListenBrainz.
- Cover art support.
- Audio visualisation and sound analysis.
- Equalizer and audio routing interface.
- Media-key integration.
- Status-bar integration and lock-screen media presentation.
- Rust-based DSP component.

Spotify desktop playback control does not require a Spotify API sign-in. Features that use Spotify's Web API require a developer application and the user's own client ID. Spotify's platform restrictions mean Sonora does not claim to provide lyrics, visualisation, analysis or mixing of Spotify's protected audio stream.

Sonora's external discovery and lyrics integrations are optional and documented in its application guide.

**Useful shortcuts**

| Shortcut | Action |
|---|---|
| `Super + N` | Open or close the studio |
| `Super + Shift + N` | Open the mini-player |

<!-- SCREENSHOT: Sonora full music studio.
     Suggested file: assets/screenshots/aether-sonora-studio.png -->

<!-- SCREENSHOT: Sonora mini-player and visualiser.
     Suggested file: assets/screenshots/aether-sonora-mini-player.png -->

## Aether Omen

**A hardware control and diagnostics centre.**

Aether Omen is a hardware monitor, task manager, diagnostics interface, game overlay and benchmark suite. Its current implementation is specifically designed around the **HP Omen 16 with Ryzen 7 7840HS, RTX 4060 Laptop GPU and Radeon 780M**, running CachyOS and Hyprland.

It is not currently a universal hardware-control application. On other devices, readings may be unavailable and hardware-specific controls may not work.

### Highlights

- Live CPU and per-core monitoring.
- CPU and GPU temperatures where supported.
- Radeon and NVIDIA GPU telemetry.
- Memory, swap and process information.
- Storage and SSD health information through supported system interfaces.
- Network activity and interface information.
- Fan and battery readings where firmware exposes them.
- Power profiles and battery-aware behaviour.
- Process management and selected process controls.
- System and service diagnostics.
- Game-aware overlay.
- MangoHud integration for frame-rate information.
- Benchmarks for processor, graphics, memory and storage.
- Recording and exporting measurements.
- Hardware visualisation with a live 3D-inspired laptop scene.
- Configurable rules and suggestions.
- Battery and workload-related automation features.

### Hardware-conscious design

The interface is designed to render on the integrated Radeon GPU so the discrete RTX GPU can remain asleep when it is not needed. NVIDIA telemetry is queried in a way intended to avoid unnecessarily waking the card.

The daemon runs as a user service, communicates over a user-only socket and validates requests against a fixed set of supported operations. Benchmarks run in separate systemd units with limits.

### Hardware-specific caveats

Omen's fan controls, some sensors and firmware-specific functions depend on the target laptop. Unsupported readings are shown as unavailable rather than invented. The optional fan helper requires a separate installation step and explicit system authorisation.

<!-- SCREENSHOT: Omen overview with hardware visualisation.
     Suggested file: assets/screenshots/aether-omen-overview.png -->

<!-- SCREENSHOT: Omen diagnostics, sensors and game overlay.
     Suggested file: assets/screenshots/aether-omen-diagnostics.png -->

## Aether Capture

**Screenshots, screen recording, editing and a local capture library.**

Aether Capture is a Hyprland-focused screenshot and recording tool with an interactive selection interface, editor and local library.

### Highlights

- Region and screen screenshots.
- Active-window capture.
- Interactive selection of windows, dialogs, menus, panels and other desktop surfaces.
- Screenshot annotation and editing tools.
- Capture library and history.
- Screen recording.
- Pause and resume where supported by the recorder.
- Audio capture options.
- Instant replay, disabled by default.
- QR and barcode recognition when the optional dependency is installed.
- OCR support when English Tesseract data is installed.
- Workflow actions with command confirmation.
- Integration with global shortcuts and desktop recording indicators.

### Privacy-conscious capture

Aether Capture is designed to keep capture processing local; its application documentation states that it contains no network code. The microphone is off until enabled, recording is indicated in the desktop, and instant replay is off by default.

Redaction, blur and pixelation alter the visible captured image. The original can remain in the local library and is marked private unless the user chooses to delete originals in settings. Existing files are not silently replaced.

### Recording backends

The project supports recorder paths with different capabilities. `gpu-screen-recorder` provides features such as instant replay and additional capture modes; `wf-recorder` is an alternative. Available encoders and GPU paths depend on installed packages and hardware.

### Wayland boundaries

Aether Capture works within Wayland's security model. It does not promise unrestricted access to other applications or universal scrolling screenshots. Some UI elements are recognised from the desktop compositor, while others are detected from the captured image and may not always be identified.

<!-- SCREENSHOT: Capture region selection.
     Suggested file: assets/screenshots/aether-capture-select.png -->

<!-- SCREENSHOT: Capture editor and annotation tools.
     Suggested file: assets/screenshots/aether-capture-editor.png -->

<!-- SCREENSHOT: Capture library and recording controls.
     Suggested file: assets/screenshots/aether-capture-library.png -->

---

## Desktop-wide capabilities

Beyond the individual applications, Aether's configuration and shared components provide a number of desktop-wide workflows.

### Customisation

- Shared theme tokens for colour, typography, spacing, corner radius, glass and motion.
- Dynamic, dark, light, Aether and custom theme modes.
- Wallpaper-informed surface colours.
- Configurable dock pins and launcher organisation.
- Custom application names and icons.
- Per-component glass settings.
- Adjustable animation style and speed.
- Window border, blur, shadow and rounding controls.
- Custom lock-screen appearance.
- User-defined keyboard shortcuts and profiles.
- Per-display and per-workspace wallpaper preferences.

### Window management

- Floating window controls.
- Snap and tile layouts.
- Free-form window placement.
- Drag-to-resize snapped windows.
- Layout saving.
- Workspace and window overview.
- Keyboard-driven window switching.
- Immersive mode.
- Application-specific window rules.

### Desktop interactions

- Global shortcuts for common actions.
- Touchpad gestures for desktop actions and volume.
- Contextual dock actions.
- Notification and media integration.
- Control Center access.
- Island-style transient system feedback.
- Systemd user services and socket activation for selected backends.

<!-- SCREENSHOT: Show the same desktop with multiple theme or wallpaper variants.
     Suggested file: assets/screenshots/aether-themes.png -->

---

## Privacy and safety

Aether is built as a local desktop ecosystem, not a cloud account platform. Individual components may connect to external services when a feature requires it, but those integrations are documented by component.

Examples:

- Aether Capture's application guide describes it as having no network code.
- Aether Nexus only sends assistant context that the user attaches; it does not independently operate the desktop.
- Aether Apps previews package operations and uses polkit for privileged package commands.
- Aether Keys keeps the user's original Hyprland configuration intact and applies personal changes as an additional layer.
- Aether Omen runs its hardware daemon as the user and validates supported requests.
- Aether Sonora's Spotify Web API, MusicBrainz, ListenBrainz, Cover Art Archive and lyrics integrations have their own data flows and can be configured or disabled where supported.

No security design is perfect. Secret-pattern redaction is not a guarantee that every private value will be detected. Plugin permissions and sandboxing depend on the selected configuration and installed dependencies. Review commands, plugin permissions and external-service settings before use.

---

## Architecture

Aether is organised around a shared configuration tree and a component manifest.

```mermaid
flowchart TD
    User[User]
    Hyprland[Hyprland / Wayland session]
    Shell[Aether Shell<br/>Quickshell UI]
    Apps[Aether applications]
    Services[User services and sockets]
    Configs[Shared configuration<br/>QML · Lua · JSON]
    Manifest[packaging/manifest.toml]
    Builder[tools/aether.py<br/>deps · build · test · check · stage]
    User --> Hyprland
    Hyprland --> Shell
    Shell --> Apps
    Shell --> Services
    Apps <--> Services
    Shell <--> Configs
    Apps <--> Configs
    Manifest --> Builder
    Builder --> Apps
    Builder --> Configs
```

### Repository design

| Path | Responsibility |
|---|---|
| `apps/` | Application source, backends, launchers, services, desktop entries, icons and component-specific packaging |
| `configs/` | Shared desktop configuration, Quickshell interfaces, Hyprland Lua and application settings |
| `packaging/manifest.toml` | Central component list, dependencies, build instructions, installation destinations and file policies |
| `tools/aether.py` | Dependency reporting, builds, tests, source checks and staging |
| `docs/` | Application inventory, architecture notes and installer design rules |
| `build/` | Generated build and staging output; not intended for version control |

### Shared UI and linked components

The QML source of truth lives under `configs/quickshell`. Application directories use links into shared configuration rather than maintaining independent copies of shared interfaces. This helps keep the ecosystem consistent, but means Git symlink support is important.

### Services and IPC

Several applications separate their UI from a backend service. Depending on the component, they communicate through user-only Unix sockets, JSON-line messages, D-Bus or systemd user units. Socket activation is used where it makes sense to start a backend only when needed.

### Build and staging model

`tools/aether.py` reads `packaging/manifest.toml`. It can report dependencies, build components, run Rust tests, check the source tree and create a staged home-directory layout. Staging produces a manifest describing files, components, checksums, modes, policies and service units.

This staging system is the foundation for a future unified installer. **The repository currently does not contain a top-level `install.sh`**, and staging should not be confused with a finished one-command installer.

---

## Technology

Aether combines several languages and Linux technologies, choosing the right tool for each component.

| Technology | Role in Aether |
|---|---|
| **Hyprland** | Wayland compositor, window management and desktop integration |
| **Quickshell / QML** | Shell, panels, application interfaces and visual components |
| **Rust** | Selected backends, daemons, media/DSP and capture/hardware components |
| **C++** | Native Hyprland and Qt/KDE integrations |
| **Python** | Application-management, media and supporting backends |
| **Lua** | Hyprland configuration and desktop behaviour |
| **systemd user services** | Lifecycle management, socket activation and scheduled checks |
| **Wayland** | Display and input environment |
| **PipeWire** | Audio and recording infrastructure |
| **D-Bus / MPRIS** | Desktop and media-player integration |
| **Qt / KDE / GTK** | Native desktop application integration |

Aether is not a single-language application. Its architecture is intentionally mixed so native plugins, system integrations, UI components and service backends can use suitable technologies.

---

## Requirements and compatibility

### Current target

The repository is currently aimed at:

- Arch Linux and CachyOS package ecosystems.
- Hyprland with Lua configuration.
- Quickshell.
- A systemd user session.
- A Wayland desktop.
- The packages listed in `packaging/manifest.toml`.

The documented configuration has been tested against a specific Hyprland version (the repository's installer notes currently mention 0.57.2). Hyprland plugins and Qt/KDE plugins can be version-sensitive and may need rebuilding after system updates.

### Important compatibility notes

- **This is not currently a universal Linux desktop installer.** The project is built around Arch/CachyOS and Hyprland.
- **Aether Omen is hardware-specific.** Its current target is the HP Omen 16 configuration described above.
- **Aether Bars and Capture's `see` plugin are Hyprland-version-sensitive.**
- **Aether Files contains Qt/KDE plugins** that may need rebuilding after major framework updates.
- **Graphics configuration needs work before broad hardware support.** Current service and launcher environment settings favour Mesa/Radeon paths; the repository's installer notes explicitly identify NVIDIA-only and Intel graphics handling as an unresolved installer decision.
- Optional features depend on optional packages. Missing optional dependencies may disable only the relevant functionality.

Do not assume every component works on every Linux distribution, compositor, GPU or laptop.

---

## Build, test and stage

The repository includes a central helper:

```bash
python3 tools/aether.py list
python3 tools/aether.py deps
python3 tools/aether.py build
python3 tools/aether.py test
python3 tools/aether.py check
python3 tools/aether.py stage
```

Run these commands as a normal user, **not as root**.

### What each command does

| Command | Purpose |
|---|---|
| `list` | List known components |
| `deps` | Report missing dependencies and show relevant Arch package installation commands; it does not install them |
| `build` | Build all components, or selected components |
| `test` | Run the configured Rust test suites |
| `check` | Check links, Python/JSON/TOML syntax, shell scripts, Lua where available, hard-coded home paths, secrets, compiled artefacts and manifest references |
| `stage` | Assemble a staged home-directory tree and write a file manifest |

### Build selected components

```bash
python3 tools/aether.py build aether-bars aether-omen
python3 tools/aether.py test aether-omen
```

### Stage selected components

```bash
python3 tools/aether.py stage
```

Staging output is created under `build/stage/`. The staged tree is for inspection and for use by installation tooling; it is not a completed system installer.

Builds use a working copy under `build/work`, and logs are written under `build/logs`. Rust builds use lock files in locked mode. Aether Capture is the component that currently needs external Rust crates.

For component-specific development and installation workflows, consult the README inside each `apps/aether-*` directory.

---

## Installation status

> [!WARNING]
> **The unified one-command installer is not implemented yet.** The repository's `docs/INSTALLER.md` explicitly describes the planned installer rules and confirms that the root-level `install.sh` does not exist.

The project has a central manifest, dependency reporting, build/test/check commands and staging support. Some individual applications also include their own development-oriented `install.sh` and `uninstall.sh` scripts.

A typical development preparation flow is:

```bash
git clone https://github.com/yggdrAI/Aether.git
cd Aether

python3 tools/aether.py deps
python3 tools/aether.py check
python3 tools/aether.py build
python3 tools/aether.py test
python3 tools/aether.py stage
```

`deps` reports what is missing; it does not install packages. Review the output before installing dependencies. Do not treat the commands above as a one-command desktop installation.

The intended future experience is a unified installer that detects the environment, checks dependencies, builds components, asks before privileged operations, preserves user configuration, handles loaded plugins safely and records exactly what it installs. The design rules are documented in [`docs/INSTALLER.md`](docs/INSTALLER.md).

---

## Project structure

```text
Aether/
├── apps/
│   ├── aether-apps/       # Application and package manager
│   ├── aether-bars/       # Hyprland floating window controls
│   ├── aether-capture/    # Screenshot, recording and editor
│   ├── aether-files/      # Dolphin, Qt style, icons and actions
│   ├── aether-keys/       # Shortcut manager
│   ├── aether-lock/       # Lock-screen launcher and integration
│   ├── aether-nexus/      # Launcher, search, commands and assistant
│   ├── aether-omen/       # Hardware monitor and diagnostics
│   ├── aether-shell/      # Main shell launchers and services
│   ├── aether-sonora/     # Music studio and audio DSP
│   └── aether-wall/       # Wallpaper manager and renderer
├── configs/
│   ├── aether-apps/
│   ├── aether-files/
│   ├── aether-shell/
│   ├── aether-wall/
│   ├── gtk-3.0/
│   ├── gtk-4.0/
│   ├── hypr/
│   ├── kitty/
│   └── quickshell/
├── docs/
│   ├── APPS.md
│   ├── ARCHITECTURE.md
│   └── INSTALLER.md
├── packaging/
│   └── manifest.toml
└── tools/
    └── aether.py
```

---

## Known limitations

Aether is an actively developed project. The following boundaries are important and should be understood before installation or contribution:

- A unified root-level installer is not yet present.
- The current packaging target is Arch/CachyOS, not every Linux distribution.
- Graphics environment handling needs broader AMD, Intel and NVIDIA detection before claiming general hardware support.
- Aether Omen's advanced hardware features are designed for a particular HP Omen laptop and cannot be assumed to work elsewhere.
- Hyprland plugins must match the installed compositor build.
- Qt/KDE plugins may need rebuilding after framework updates.
- Wayland deliberately restricts global input observation and cross-application capture.
- Aether Nexus plugin sandboxing depends on Bubblewrap and the declared plugin permissions.
- Some application features require optional packages or user-provided service credentials.
- Aether Sonora's Spotify Web API features require a developer application and client ID.
- Some third-party services have their own privacy, availability and platform restrictions.

These limitations are part of the current engineering scope, not claims that the project has solved every Linux desktop problem.

---

## Roadmap

This roadmap reflects the direction of the project. It is not a promise that every item is already implemented.

### Foundation and reliability

- [x] Establish a multi-application source tree.
- [x] Centralise component metadata in a packaging manifest.
- [x] Add dependency reporting.
- [x] Add source build orchestration.
- [x] Add Rust test orchestration.
- [x] Add source checks and staging output.
- [ ] Complete a safe unified installer and uninstaller.
- [ ] Validate fresh-clone installation end to end.
- [ ] Expand automated integration and regression testing.
- [ ] Complete graphics detection and environment configuration for AMD, Intel and NVIDIA systems.
- [ ] Establish a documented release and upgrade process.

### Desktop experience

- [x] Shared shell, dock, status bar and Control Center.
- [x] Wallpaper manager with still, video and shader wallpapers.
- [x] Custom lock-screen integration.
- [x] Window management and floating controls.
- [x] Shared theme and motion configuration.
- [ ] Broaden compatibility testing across displays, GPUs and laptop configurations.
- [ ] Improve accessibility and keyboard navigation across every application.
- [ ] Expand user-facing documentation and troubleshooting guides.

### Applications

- [x] Application manager.
- [x] Shortcut manager.
- [x] Launcher, command interface and assistant integration.
- [x] Dolphin integration and Aether icon/style work.
- [x] Music studio and media integration.
- [x] Screenshot and recording application.
- [x] Hardware monitor and diagnostics for the target laptop.
- [ ] Expand hardware support for Aether Omen.
- [ ] Continue refining cross-application integration.
- [ ] Publish component-level development and contribution guides.

### Community and distribution

- [ ] Publish genuine screenshots and demonstration videos.
- [ ] Define and publish the project's top-level licence.
- [ ] Audit and document third-party asset provenance.
- [ ] Create tagged releases and release notes.
- [ ] Add reproducible installation and upgrade testing.
- [ ] Explore additional distribution formats after the core installer is stable.

---

## Contributing

Contributions, bug reports, documentation improvements, testing and design feedback are welcome.

### Before opening a pull request

1. Check existing issues to avoid duplicate work.
2. Explain the problem and the intended behaviour.
3. Keep changes focused on one component or concern where possible.
4. Preserve existing user configuration and data.
5. Do not silently add dependencies.
6. Document new dependencies and optional features in the manifest and relevant application guide.
7. Run the relevant checks and tests.

Suggested checks:

```bash
python3 tools/aether.py check
python3 tools/aether.py test
git diff --check
```

For component changes, run the relevant build and test commands as well.

### Component development

- Read [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) before changing shared structure.
- Read [`docs/APPS.md`](docs/APPS.md) for the component inventory and dependencies.
- Update `packaging/manifest.toml` when dependencies, build steps or staged files change.
- Keep shared QML in its canonical location under `configs/quickshell`.
- Preserve relative symlinks and verify that they work in a fresh clone.
- Never overwrite a loaded Hyprland plugin in place; follow the component's safe reload procedure.
- Do not commit generated build outputs, personal machine paths, credentials, logs or compiled binaries.

Bug reports should include the distribution, compositor and version, relevant component, steps to reproduce, expected and actual behaviour, and relevant logs with personal information removed.

---

## Credits and third-party work

Aether stands on the work of the wider open-source ecosystem. The repository's [`docs/APPS.md`](docs/APPS.md) records several direct credits and licence notes, including:

- **Hyprland** — Wayland compositor and plugin ecosystem.
- **Quickshell** — shell and QML runtime foundation.
- **KDE / Dolphin** — file manager and desktop integration foundations.
- **hyprbars** — Aether Bars' base, under BSD 3-Clause terms as recorded in its component directory.
- **JetBrains Mono** — font assets with OFL 1.1 licensing.
- **Lucide** — icon work with ISC licensing.
- **Material Symbols** — icon font under Apache 2.0.
- **Breeze** — the referenced KDE icon asset and Dolphin interface components under their respective LGPL terms.
- **Rust, Qt, Python and the many libraries** used by the individual components.

This list is not a substitute for the licence notices shipped with each dependency or asset. Consult the relevant source and licence files before redistributing a component or asset.

---

## License

**Project-wide licence: to be confirmed.**

The repository contains component-specific and third-party licence notices, but the inspected project root does not currently establish one clear top-level licence for the complete Aether project. Until the maintainers choose and add a project-wide licence, do not assume that every file is available under MIT, GPL or Apache terms.

Third-party components remain governed by their own licences. See the licence files and [`docs/APPS.md`](docs/APPS.md) for the credits currently documented.

---

<div align="center">

### Make the desktop yours.

**Aether is an evolving attempt to bring the power of Linux together with the cohesion of a purpose-built desktop.**

Built in the open. Designed to be explored. Made to be shaped.

[GitHub](https://github.com/yggdrAI/Aether) · [Issues](https://github.com/yggdrAI/Aether/issues) · [Discussions](https://github.com/yggdrAI/Aether/discussions)

</div>

<!-- FINAL SCREENSHOT PLACEHOLDER:
     Add a polished closing desktop screenshot or a short GIF.
     Suggested file: assets/screenshots/aether-showcase.gif -->
