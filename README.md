<div align="center">
<img src="assets/horizon.svg" width="78" alt="">

# Horizon

English · [Svenska](README.sv.md)

A compact glass taskbar for Windows 11 x64, built in Rust.

**[Download Horizon 0.5.5 preview (unsigned)](https://github.com/nlagstrom/Horizon-Standard/releases/download/v0.5.5/Horizon-Setup.exe)** · **[Stable release for Windows](https://github.com/nlagstrom/Horizon-Standard/releases/latest/download/Horizon-Standard-Setup.exe)** · [Download demo · 38s](https://github.com/nlagstrom/Horizon-Standard/releases/download/v0.5.2/Horizon-Standard-0.5.2-Reddit-EN.mp4) · [Release notes](https://github.com/nlagstrom/Horizon-Standard/releases/tag/v0.5.5)

[Code signing policy](SIGNING.md) · [Privacy](PRIVACY.md) · [MIT](LICENSE)

</div>

https://github.com/user-attachments/assets/441f0b66-4432-4553-9581-a0eb598a472d

## Horizon 0.5.5 preview

Horizon Standard is now **Horizon**. Existing users can update in place. Your settings and favorites stay in the same folder.

- Drag favorites into order, use the arrows or sort A–Z. The dock uses the same order.
- Scroll over the speaker or media card to change volume by two percentage points per notch.
- Right-click an app for shortcuts, including private windows in supported browsers.
- Click × to close a window normally. **End task** immediately stops the selected process without confirmation. Unsaved work in its windows can be lost.

[Download the 0.5.5 installer (unsigned)](https://github.com/nlagstrom/Horizon-Standard/releases/download/v0.5.5/Horizon-Setup.exe)

Right-click the bar and turn on **Dock** in Settings. Click the four squares between Search and Open windows to toggle the dock. Hover over icons to magnify them. Click to launch or focus an app, click again to minimize it, and click once more to restore it. Pin apps from Start with the star. The dock shows up to 12 favorites, including Microsoft Store apps.

[Get the unsigned preview and Horizon Agent](https://github.com/nlagstrom/Horizon-Standard/releases/tag/v0.5.5) · [Server guide](Servers.txt)

Right-click and choose **Modules**. Choose what appears, bind local apps and add HTTPS shortcuts. Connect up to six Linux servers using your own OpenSSH aliases, including over an existing WireGuard tunnel. Server polling is off by default. The agent runs on demand without listening on a new port.

![Server panel showing sample data](assets/servers.png)

![Horizon showing system performance](assets/performance.png)

Search apps, pin favorites and switch windows with live previews. Click the clock for your calendar and weather, or check system usage without leaving your desktop. The screenshots and silent tour use sample data.

## First launch

1. Close any running copy of Horizon. Run the installer and select English or Swedish. Sign-in startup is optional and selected by default.
2. Move the pointer to the center of the bottom edge. Right-click the bar for Settings. Auto uses Swedish on Swedish Windows and English elsewhere. Choose either language manually at any time.
3. Set the bar height (20–72 px) independently of its width. Use Ctrl + mouse wheel over a panel to scale all seven panels together (60–100%). Start and the bar keep their size.

**Back to Windows** — Horizon hides the primary taskbar by default. Press **Ctrl+Alt+F11** to bring it back. The Windows key still opens Start. A helper restores the taskbar if Horizon exits unexpectedly. For a side-by-side trial, launch `HorizonStandard.exe --try`.

![Appearance and language settings](assets/settings.png)

## Privacy and updates

No account required. Preferences stay in `%LOCALAPPDATA%\Horizon Standard\val.json`. Horizon checks GitHub daily for a stable release unless you disable checks. You choose when to download and install it. Optional weather sends the city for lookup and coordinates for forecasts to [Open-Meteo](https://open-meteo.com/) (location data by GeoNames).

The installer is unsigned. Compare the output of `Get-FileHash .\Horizon-Setup.exe` with the SHA-256 file on the release page.

[Manual](Manual.txt) · [Report a bug](https://github.com/nlagstrom/Horizon-Standard/issues/new?template=bug_report.yml) · [Suggest a feature](https://github.com/nlagstrom/Horizon-Standard/issues/new?template=feature_request.yml)

## Build from source

Use stable Rust for x86_64-pc-windows-gnu, w64devkit with windres and NSIS 3.13 with both languages on PATH. Run in PowerShell.

    $env:RUSTFLAGS = "-C link-self-contained=yes --remap-path-prefix=$HOME=USER"
    cargo build --release --locked
    $bin = (Resolve-Path target/release/horizon-standard.exe).Path
    New-Item -ItemType Directory -Force ../outputs | Out-Null
    $guard = (Resolve-Path target/release/horizon-standard-guard.exe).Path
    makensis /INPUTCHARSET UTF8 "/DBIN=$bin" "/DGUARD=$guard" setup.nsi

Adjust target paths if CARGO_TARGET_DIR is set. Run `cargo test --release --locked` and launch the app with `--check` in a writable directory. Wait for exit code 0 and inspect diagnostic.txt. Add `--weather-test` to test a Berlin lookup. Keep diagnostics and local renders private.
