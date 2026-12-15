# Architecture

PulseControl is a native Rust application. The egui desktop layer renders snapshots from a background worker. Changing settings sends typed commands across a channel instead of doing firmware work on the UI thread.

```mermaid
flowchart TD
    UI[Native desktop UI] -->|Typed commands| Engine[Background control engine]
    Engine -->|State snapshots| UI
    Engine --> Rules[Explicit automation rules]
    Engine --> Smart[Adaptive policy and aggregate learning]
    Engine --> Hardware[Capability-gated hardware interface]
    Hardware --> Windows[Windows / Lenovo APIs]
    Hardware --> Linux[Linux kernel sysfs]
    Engine --> Local[Local configuration]
```

## Policy and safety

Explicit rules are first-match per control; Smart Mode fills in remaining settings. A manual change suspends adaptive behavior temporarily. Timed full-charge windows deliberately override a matching charge setting and persist the previous state for restoration on a subsequent launch. Hardware APIs operate only on detected interfaces. The app starts without applying adaptive settings until enabled.

Platform-specific limitations are surfaced in the UI, not silently emulated. Windows may require an explicit elevated launch on some machines. Linux uses kernel-supported interfaces and scoped permissions.
