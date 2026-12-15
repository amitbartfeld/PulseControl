# Changelog

## 0.7.0

- **New interface**: Rebuilt from scratch around a calmer, warmer visual language: neutral palette with a single accent, Bahnschrift display numerals, settings-style grouped rows instead of card grids, and a content column that stays readable at any window size.
- **Motion**: Sliding navigation highlight, segmented controls with a moving thumb, animated toggles, slider and radio choices, fade-and-rise page and setup transitions, a counting battery figure, a charging shimmer on the battery bar, a non-intrusive progress line while the engine is busy, and toast notifications that slide in and dismiss themselves. All of it respects **Reduce motion**.
- **No text selection**: Labels can no longer be highlighted by clicking or dragging anywhere in the app.
- **Per-feature Smart Mode**: Choose independently whether Smart Mode manages the power mode, battery care, predictive full charge, and (new) the display refresh rate. Existing settings migrate automatically.
- **Battery page**: Each charging mode is explained in plain language, the "charge to full" window now offers 1, 2 or 4 hours, Smart battery care can be configured in place, and health/capacity figures have their own section with an explanation of why limiting charge helps.
- **Clearer Efficiency Mode page**: The WhatsApp fix explains why Windows throttles it and what each of the four layers changes, with a simple checklist of what's already applied.
- Manual refresh-rate changes now pause Smart Mode for an hour, like other manual changes.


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
