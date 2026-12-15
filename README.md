<div align="center">

<img src="assets/PulseControl.png" width="76" alt="PulseControl logo" />

# PulseControl

**A lightweight native control center for your laptop.**

Adaptive power and battery management, without the bloat.

[![CI](https://github.com/amitbartfeld/PulseControl/actions/workflows/ci.yml/badge.svg)](https://github.com/amitbartfeld/PulseControl/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/amitbartfeld/PulseControl?color=355bd6)](https://github.com/amitbartfeld/PulseControl/releases/latest)
![Rust](https://img.shields.io/badge/Rust-native-000000?logo=rust)
![Platforms](https://img.shields.io/badge/platform-Windows%20%7C%20Linux-355bd6)

[**Download PulseControl**](https://github.com/amitbartfeld/PulseControl/releases/latest) · [Features](#features) · [Installation](#installation) · [Compatibility](#compatibility) · [Development](#development)

</div>

<p align="center"><img src="docs/screenshots/light.png" width="95%" alt="PulseControl in light mode" /></p>
<p align="center"><em>Native desktop interface with illustrative device telemetry.</em></p>

## Why PulseControl?

Laptop utilities should do useful work in the background without demanding your attention. PulseControl is a native Rust application that unifies available battery, power, and device controls. Its optional adaptive policy learns aggregate charging habits locally and adjusts settings to fit your workflow.

There is no browser server, cloud account, embedded Chromium, or telemetry. Hardware calls and the adaptive engine run separately from the interface.

## Features

| | Feature | Description |
| :-- | :-- | :-- |
| **01** | Smart management | Adaptive power mode based on AC/battery state and sustained workload. |
| **02** | Battery care | Firmware-defined conservation mode or charge threshold when supported; optional predictive charging. |
| **03** | Quick profiles | Quiet, Balanced, Performance, and Windows global shortcuts. |
| **04** | Charge for a trip | Temporary full-charge window with automatic restoration of the previous setting when the app is running. |
| **05** | Your automation | Rules based on plugged-in state, battery percentage, and running applications. |
| **06** | Native experience | System-aware light/dark themes, subtle event-driven animations, and a reduce-motion preference. |
| **07** | Background operation | Sign-in startup, Windows tray integration and minimize fallback, single-instance reopening. |
| **08** | Device diagnostics | Show detected capability and permission problems; copy diagnostics for troubleshooting. |

<details>
<summary><strong>Dark mode preview</strong></summary>
<br/>
<img src="docs/screenshots/dark.png" alt="PulseControl dark mode with illustrative telemetry" width="95%" />
</details>

## Installation

Get the latest verified assets from [GitHub Releases](https://github.com/amitbartfeld/PulseControl/releases/latest).

| Platform | Package | Notes |
|---|---|---|
| Windows x64 | `PulseControl_Setup_<version>.exe` | Per-user installer, Start Menu entry, onboarding, optional automatic startup and uninstall support. |
| Windows x64 | `PulseControl-windows-x86_64.zip` | Portable executable for manual use. |
| Linux x86-64 | `PulseControl-linux-x86_64.AppImage` or `.tar.gz` | Mainstream glibc-based desktop distributions. |
| Linux ARM64 | `PulseControl-linux-aarch64.AppImage` or `.tar.gz` | Native ARM64 desktop package, when successfully built and tested. |

AppImage packages are included only when the package passes the Linux startup smoke test. A portable archive is the fallback. Builds target Ubuntu 22.04's glibc baseline; newer glibc distributions with a compatible desktop runtime should work. Alpine/musl, older glibc releases, unusual architectures, and all vendor firmware combinations are not guaranteed.

### Windows

Run the installer, then finish the setup wizard. Start at sign-in is enabled by default and can be changed in Settings. Closing the window keeps the engine running; use **Exit** from the tray or Settings to stop it. The installer and executable are unsigned, and Windows may show an unfamiliar application notice. The installer is built with Inno Setup's personal/non-commercial compiler license.

### Linux

For an AppImage, keep it in a permanent location, make it executable, then launch:

```sh
chmod +x PulseControl-linux-x86_64.AppImage
./PulseControl-linux-x86_64.AppImage
```

If FUSE is unavailable, try `APPIMAGE_EXTRACT_AND_RUN=1 ./PulseControl-linux-x86_64.AppImage` or use the portable archive. Select the ARM64 package on an ARM64 laptop.

Portable archive:

```sh
tar -xzf PulseControl-linux-x86_64.tar.gz
cd PulseControl-linux-x86_64
./pulsecontrol
```

Optional user-local desktop integration: `./install.sh`. `./uninstall.sh` removes the user-local binary, shortcuts and startup entry, preserving preferences. No root installation is required. On Linux, closing minimizes the app; sign-in autostart uses the standard XDG mechanism. Windows-specific tray and global hotkeys are not yet implemented for Linux.

## Compatibility

PulseControl uses supported OS and vendor interfaces only. It **does not** write arbitrary EC registers or flash firmware. A visible capability may require administrator or scoped device permissions. Exact support depends on the hardware model, BIOS/firmware and installed driver.

- **Windows:** Windows power overlays, internal display brightness, Lenovo EnergyDrv charging and always-on USB controls, and supported GameZone WMI thermal profiles.
- **Linux:** Kernel platform profile, supported IdeaPad conservation / charge types, ThinkPad charge-end thresholds, internal display and keyboard backlight interfaces.
- **Not implemented:** Custom fan curves or arbitrary RPM control, GPU MUX, BIOS edits, undervolting, keyboard RGB, and complete temperature/clock monitoring.

Use **Hardware → Run device diagnostics** to check your machine. Do not disable vendor firmware safeguards. Verify the controls manually before enabling automatic rules. The application cannot manufacture a charge threshold if the firmware does not expose one.

## Development

See [CONTRIBUTING.md](CONTRIBUTING.md) and the [architecture overview](docs/architecture.md).

```sh
git clone https://github.com/amitbartfeld/PulseControl.git
cd PulseControl
cargo build --release --locked
cargo test --locked
```

Windows requires a Rust toolchain and the appropriate native compiler tools. Linux requires X11 or Wayland and a working OpenGL/Mesa stack. Inno Setup is needed only to compile `installer.iss` for Windows; the Rust binary does not depend on Inno Setup at runtime.

The repository includes a native [CI workflow](.github/workflows/ci.yml) and a [Linux release workflow](.github/workflows/linux-release.yml) that compiles and runs a read-only probe, tests, and a headless native-window smoke test for each supported Linux architecture.

### CLI

```sh
pulsecontrol probe            # read-only device capabilities
pulsecontrol set power quiet  # only if detected on your device
pulsecontrol --background     # launch minimized / tray
```

Windows also supports `pulsecontrol --quit` for a graceful shutdown of the running instance.

## Privacy & reliability

Learning and configuration are stored locally. Process-based automation checks configured application names only when such rules are active. Animations are bounded to UI changes rather than using a permanent animation loop. No unsigned low-level driver or firmware update mechanism is installed. See [SECURITY.md](SECURITY.md) for reporting security concerns.

## Project status

PulseControl is an early-stage utility. Hardware support is intentionally capability-gated. Native software tests are not a substitute for testing charge or thermal writes on the exact laptop model. File a [bug report](https://github.com/amitbartfeld/PulseControl/issues/new/choose) with the OS, model, version, steps and redacted device diagnostics.

See [CHANGELOG.md](CHANGELOG.md) for release history and [ThirdPartyNotices.zip](ThirdPartyNotices.zip) for dependency licenses. The project's own source redistribution licensing is not specified unless a LICENSE file is present.

<div align="center">
<strong>Created by Amit Bartfeld</strong><br/>
<a href="https://github.com/amitbartfeld">GitHub profile</a>
</div>
