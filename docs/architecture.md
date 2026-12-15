# Architecture

PulseControl is a native Rust application. The `egui` desktop layer (`src/desktop.rs`) renders snapshots from a background worker (`src/engine.rs`). User actions send typed commands across a channel instead of blocking the UI thread on firmware, registry, or process operations.

```mermaid
flowchart TD
    UI[Native desktop UI] -->|Typed commands| Engine[Background control engine]
    Engine -->|State snapshots| UI
    Engine --> Rules[Explicit automation rules]
    Engine --> Smart[Adaptive policy and aggregate learning]
    Engine --> Guard[App Efficiency Mode Guard]
    Engine --> Tools[Keep Awake, RAM Trim & System Utilities]
    Engine --> Hardware[Capability-gated hardware & telemetry]
    Hardware --> Windows[Windows / Lenovo / SetupAPI / Display]
    Hardware --> Linux[Linux kernel sysfs / procfs]
    Guard -->|On-demand UAC| PolicyCLI[pulsecontrol policy apply / remove]
    Engine --> Local[Local TSV configuration]
```

## Policy and safety

Explicit rules are first-match per control; Smart Mode fills in remaining settings. Manual power/charge changes suspend adaptive overrides for one hour. Timed full-charge windows deliberately override a matching charge setting and persist the previous state for restoration on a subsequent launch.

Hardware APIs operate only on detected interfaces (`SetupAPI` battery IOCTLs, Windows power overlays, Lenovo `EnergyDrv` / GameZone WMI, `EnumDisplaySettingsW`, Linux `/sys` interfaces). Machine-wide IFEO policies for App Efficiency Mode Guard execute through a scoped elevated invocation of `pulsecontrol policy` only when the user explicitly requests a permanent policy, keeping the background tray app unprivileged.
