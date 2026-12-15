# Changelog

## 0.6.0

- **Complete UI redesign**: Clean left-sidebar navigation rail, refined Light and Dark color palettes with subtle elevation shadows, custom painted vector icons, live CPU & RAM sparklines, animated color-coded battery gauge, smooth brightness slider, and rich Windows system tray menu using the brand icon.
- **Efficiency Mode** *(Windows)*: Dedicated one-click permanent WhatsApp Desktop fix (IFEO `PerfOptions`, WebView2 anti-throttling flags, UWP background access, and clean restart) with clear explanation of what it changes and why it's needed, plus universal exemptions for any running or custom application via native Win32 `SetProcessInformation` (`ProcessPowerThrottling`) and optional UAC-elevated permanent policy.
- **Power-user Tools**: Keep Awake (Caffeine) timer (`Keep Display On` or `System Only`), Smart Memory RAM working-set optimizer, 1-click Quick Scenes (`Desk Docked`, `On the Go`, `Presentation`, `Heavy Workload`), Windows Game Mode toggle, Battery Report generator, DNS cache flush, and Explorer restart.
- **Richer Hardware & Telemetry**: Native laptop model detection, `SetupAPI`/sysfs battery health %, cycle count, live charge/discharge wattage, voltage, estimated time remaining, display refresh rate control when supported, and `above` battery-threshold automation rules with a live running-app picker.
- **Fix**: Settings page title ordering and cleaner scrolling activity log.

## 0.5.0

- System theme detection and persisted System / Light / Dark override.
- Smooth battery indicator, Smart Mode toggle, navigation feedback and transient page transitions.
- Reduce animations preference.
- Native Linux packaging and smoke-test automation for x86-64 and ARM64.

## 0.4.0

- Redesigned light and dark dashboard.
- Background reopen and explicit shutdown integration, with installer upgrade fallback.

## 0.3.0

- Windows installer, onboarding and selected-by-default sign-in startup.
- Temporary full-charge window, timed Smart Mode pauses and persisted shortcuts.
