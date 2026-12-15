<div align="center">

<img src="assets/PulseControl.png" width="76" alt="PulseControl logo" />

# PulseControl

**A lightweight native control center for your laptop.**

Adaptive power & battery management, Windows Efficiency Mode control, and power-user utilities — without the bloat.

[![CI](https://github.com/amitbartfeld/PulseControl/actions/workflows/ci.yml/badge.svg)](https://github.com/amitbartfeld/PulseControl/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/amitbartfeld/PulseControl?color=4a760c)](https://github.com/amitbartfeld/PulseControl/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/amitbartfeld/PulseControl/total?color=4a760c)](https://github.com/amitbartfeld/PulseControl/releases)
![Rust](https://img.shields.io/badge/Rust-native-000000?logo=rust)
![Platforms](https://img.shields.io/badge/platform-Windows%20%7C%20Linux-4a760c)

[**Download PulseControl**](https://github.com/amitbartfeld/PulseControl/releases/latest) · [Features](#features) · [Efficiency Mode](#efficiency-mode-windows) · [Installation](#installation) · [Compatibility](#compatibility) · [Development](#development)

</div>

<p align="center"><img src="docs/screenshots/light.png" width="95%" alt="PulseControl overview in light mode" /></p>
<p align="center"><em>Overview: live battery state, power mode, quick controls and system activity.</em></p>

## Why PulseControl?

Laptop utilities should do useful work in the background without demanding your attention or burning RAM. PulseControl is a native Rust application (`eframe`/`egui`) that unifies battery care, hardware controls, Windows Efficiency Mode exemptions, and everyday utilities into a fast, self-contained binary.

There is no browser server, cloud account, embedded Chromium, or telemetry. Hardware calls, Win32 process policies, and the adaptive engine run cleanly off the UI thread.

## Features

| | Feature | Description |
| :-- | :-- | :-- |
| **01** | **Smart Mode, your way** | Pick exactly what adapts: power mode (Quiet on battery, Balanced on AC, Performance under sustained load), battery care, predictive full charge, and refresh rate. Each switch is independent. |
| **02** | **Battery care** | Every charging mode explained in plain language (Standard, Conservation, Rapid, or a 50–100% limit on Linux), plus a one-off "charge to full for 1, 2 or 4 hours" window that restores your mode afterwards. |
| **03** | **Battery health** | Health %, cycle count, full vs. design capacity, voltage and live charge/discharge wattage with time-to-empty or time-to-full. |
| **04** | **Efficiency Mode** *(Windows)* | One-click permanent WhatsApp Desktop fix, with an explanation of why it's needed and what each layer changes, plus the same protection for any app you choose. |
| **05** | **Device controls** | Brightness, refresh rate, always-on USB, firmware thermal profile and keyboard backlight, shown only when your hardware supports them. |
| **06** | **Tools** | Keep awake (screen on or system only, timed or indefinite), memory trim, one-click scenes, Game Mode, battery report, DNS flush and Explorer restart. |
| **07** | **Rules** | First-match rules triggered by AC/battery, battery thresholds and running or absent apps. Rules run before Smart Mode. |
| **08** | **Native and calm** | Light, dark or system theme; animated navigation, toggles and transitions (with a reduce-motion switch); no text selection getting in the way; tray quick actions. |

<details>
<summary><strong>More screenshots</strong></summary>
<br/>
<p><strong>Overview (dark)</strong></p>
<img src="docs/screenshots/dark.png" alt="PulseControl overview in dark mode" width="95%" />
<br/><br/>
<p><strong>Battery: charging modes explained</strong></p>
<img src="docs/screenshots/battery.png" alt="PulseControl battery page" width="95%" />
<br/><br/>
<p><strong>Automation: choose what Smart Mode controls</strong></p>
<img src="docs/screenshots/automation.png" alt="PulseControl automation page" width="95%" />
<br/><br/>
<p><strong>Efficiency Mode (Windows): the WhatsApp fix and any other app</strong></p>
<img src="docs/screenshots/efficiency-mode.png" alt="PulseControl Efficiency Mode page" width="95%" />
<br/><br/>
<p><strong>Tools</strong></p>
<img src="docs/screenshots/tools.png" alt="PulseControl tools page" width="95%" />
</details>

## Efficiency Mode (Windows)

Windows 11 automatically places background apps — especially **WhatsApp Desktop** and its embedded WebView2 processes — into **Efficiency Mode (EcoQoS)** whenever minimized, covered, or idle, causing delayed messages, late notifications, and sluggish wake-ups.

On Windows, PulseControl includes a dedicated **Efficiency Mode** page (omitted on Linux builds where EcoQoS does not exist) with:

- **One-Click Permanent WhatsApp Fix**: Live status check and single-button fix covering all four layers:
  1. **Live EcoQoS Guard**: Clears Efficiency Mode (`SetProcessInformation` / `ProcessPowerThrottling`) and priority throttling on running WhatsApp and WebView2 processes automatically.
  2. **IFEO Registry Policy**: Sets `UseEcoQoS = 0` and Normal CPU priority for `WhatsApp.exe` and `WhatsApp.Root.exe` across reboots and app updates.
  3. **WebView2 Anti-Throttle**: Sets `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` at the machine level to disable background timer throttling and window occlusion pausing.
  4. **Background Access**: Grants Microsoft Store / MSIX WhatsApp packages unrestricted background execution and Battery Saver bypass.
- **Any Application**: Pick directly from live running processes, click one-tap presets (Discord, Microsoft Teams, Slack, Telegram, Spotify, Chrome, Edge, Brave), or enter any custom executable — with optional permanent IFEO policy via a single UAC prompt (while keeping the main app unprivileged).

## Installation

Get the latest verified assets from [GitHub Releases](https://github.com/amitbartfeld/PulseControl/releases/latest).

| Platform | Package | Notes |
|---|---|---|
| Windows x64 | `PulseControl_Setup_<version>.exe` | Per-user installer, Start Menu entry, onboarding, optional automatic startup and uninstall support. |
| Windows x64 | `PulseControl-windows-x86_64.zip` | Portable executable for manual use. |
| Linux x86-64 | `PulseControl-linux-x86_64.AppImage` or `.tar.gz` | Mainstream glibc-based desktop distributions. |
| Linux ARM64 | `PulseControl-linux-aarch64.AppImage` or `.tar.gz` | Native ARM64 desktop package, when successfully built and tested. |

AppImage packages are included only when the package passes the Linux startup smoke test. A portable archive is the fallback. Builds target Ubuntu 22.04's glibc baseline; newer glibc distributions with a compatible desktop runtime should work.

### Windows

Run the installer, then finish the 3-step setup wizard. Start at sign-in is enabled by default and can be changed in Settings. Closing the window keeps the engine running in the system tray; right-click the tray icon for quick profile switches, Keep Awake, battery conservation, WhatsApp Efficiency Mode fix, or **Exit**. The installer and executable are unsigned, and Windows may show an unfamiliar application notice. The installer is built with Inno Setup's personal/non-commercial compiler license.

### Linux

For an AppImage, keep it in a permanent location, make it executable, then launch:

```sh
chmod +x PulseControl-linux-x86_64.AppImage
./PulseControl-linux-x86_64.AppImage
```

If FUSE is unavailable, try `APPIMAGE_EXTRACT_AND_RUN=1 ./PulseControl-linux-x86_64.AppImage` or use the portable archive:

```sh
tar -xzf PulseControl-linux-x86_64.tar.gz
cd PulseControl-linux-x86_64
./pulsecontrol
```

Optional user-local desktop integration: `./install.sh` (`./uninstall.sh` removes shortcuts and startup entry while preserving preferences). No root installation is required.

## Compatibility

PulseControl uses supported OS and vendor interfaces only. It **does not** write arbitrary EC registers or flash firmware.

- **Windows:** Native `SetupAPI` battery IOCTL telemetry (design/full capacity, cycle count, live wattage, voltage), Windows power overlays, smooth WMI display brightness, display refresh rate (`EnumDisplaySettingsW` / `ChangeDisplaySettingsExW`), Lenovo `EnergyDrv` charging and always-on USB controls, GameZone WMI thermal profiles (requires admin on some models), Win32 `ProcessPowerThrottling` + IFEO policies, `SetThreadExecutionState` Keep Awake, and `GlobalMemoryStatusEx` working-set trimming.
- **Linux:** Kernel platform profile, `/sys/class/power_supply` battery health & wattage telemetry, IdeaPad conservation / charge types, ThinkPad charge-end thresholds, internal display and keyboard backlight interfaces, and `systemd-inhibit` Keep Awake.
- **Not implemented:** Custom fan curves or arbitrary RPM control, GPU MUX, BIOS edits, undervolting, keyboard RGB, or CPU/GPU temperature sensors.

Use **Settings → Run diagnostics** to inspect detected interfaces and permission errors.

## Development

See [CONTRIBUTING.md](CONTRIBUTING.md) and the [architecture overview](docs/architecture.md).

```sh
git clone https://github.com/amitbartfeld/PulseControl.git
cd PulseControl
cargo build --release --locked
cargo test --locked
```

Windows requires a stable Rust toolchain and MSVC / Windows SDK build tools. Linux requires X11 or Wayland and a working OpenGL/Mesa stack. Inno Setup 6 is needed only to compile `installer.iss`.

The repository includes a native [CI workflow](.github/workflows/ci.yml) (`windows-latest` and `ubuntu-22.04`) and a [Linux release workflow](.github/workflows/linux-release.yml).

### CLI

```sh
pulsecontrol probe                              # read-only device capabilities & telemetry
pulsecontrol set power quiet                    # set a detected control (e.g. power, charge, brightness, refresh_rate)
pulsecontrol policy apply --exe WhatsApp.exe    # Windows: apply machine-wide IFEO EcoQoS policy (requires admin)
pulsecontrol --background                       # launch minimized / tray
pulsecontrol --quit                             # gracefully shut down running instance (Windows)
```

## Privacy & reliability

Smart Mode feature choices, learned charging averages, automation rules, and Windows Efficiency Mode exemptions are stored locally (`%LOCALAPPDATA%\PulseControl` on Windows, `~/.config/PulseControl` on Linux). Process checks run locally with no telemetry or cloud communication.

## Project status

PulseControl is actively evolving and hardware controls are intentionally capability-gated. File a [bug report](https://github.com/amitbartfeld/PulseControl/issues/new/choose) with your OS, laptop model, version, steps, and redacted diagnostics.

See [CHANGELOG.md](CHANGELOG.md) for release history and [ThirdPartyNotices.zip](ThirdPartyNotices.zip) for dependency licenses.

<div align="center">
<strong>Created by Amit Bartfeld</strong><br/>
<a href="https://github.com/amitbartfeld">GitHub profile</a>
</div>
