# Pelican Down

A fast, simple download manager for **Windows, macOS and Linux**. Pelican Down splits each file into parallel parts, resumes broken downloads, and takes downloads straight from your browser.

## Features

- **Parallel parts**: up to 8 connections per file (you can change this), with resume after a break or a restart.
- **Browser add-on** for Chrome, Edge and other Chromium browsers: takes the file types you choose, with cookies and the page address, and adds a "Download with Pelican Down" right-click entry.
- **Video bar**: a small bar over videos on web pages lets you pick a quality and save it. A video helper (yt-dlp, ffmpeg and Deno) installs and updates itself from its makers, and each file is checked against its published checksum.
- **Queues and schedules**, categories with their own folders, a speed limit, and a daily data limit.
- **HTTP, HTTPS and FTP**, proxies (system, manual or a configuration script), sign-ins per site, and dial-up/VPN connections.
- **Simple and Advanced views**, **Auto / Light / Dark theme**, and adjustable text size.
- Sounds when a download finishes or fails, shut down when downloads are done, and start at login.
- Saved passwords are encrypted: with Windows' own protection, with a key in the macOS Keychain, or with a private key file on Linux.

## Download

Get the latest release from the [Releases page](https://github.com/myominnoo/pelican-down/releases/latest).

| System | File | Notes |
|---|---|---|
| Windows 10/11 (64-bit) | `pelican-down-setup-<version>-x64.exe` | Installs for you only; no administrator needed. |
| | `pelican-down-<version>-windows-x64.msi` | For managed installs. |
| | `pelican-down-<version>-windows-x64-portable.zip` | Runs from any folder; settings stay beside it. |
| macOS 11 or later (Apple silicon and Intel) | `pelican-down-<version>-macos-universal.dmg` | Drag Pelican Down to Applications. |
| Linux x86_64 | `pelican-down-<version>-linux-x86_64.AppImage` | Any recent distribution: make it executable, then run it. |
| | `.deb` / `.rpm` | Debian, Ubuntu, Mint / Fedora, openSUSE, RHEL. |
| | `.tar.gz` | A plain `usr/` tree. |

### Opening it the first time

- **macOS**: the app isn't notarized by Apple yet, so the first time, right-click (or Control-click) Pelican Down in Applications and choose **Open**, then **Open** again. If macOS still refuses, open **System Settings > Privacy & Security** and press **Open Anyway**.
- **Windows**: if SmartScreen warns about an unknown publisher, press **More info**, then **Run anyway**.
- **Linux (AppImage)**: `chmod +x pelican-down-*.AppImage && ./pelican-down-*.AppImage`. The `.deb` and `.rpm` add Pelican Down to your app menu.

## Set up the browser add-on

1. In Pelican Down, open **Settings > General > Browser add-on > Set up**.
2. Press **Chrome** or **Edge** to open the browser's extensions page, and turn on **Developer mode**.
3. Press **Load unpacked** and paste the folder Pelican Down copied for you.

Pelican Down registers its browser link for Chrome, Edge, Chromium, Brave and Vivaldi on every system.

## The video helper

Videos from YouTube and similar sites need the video helper. Turn on **Install and update automatically** in Settings, or press **Install now**. Pelican Down downloads the right versions for your system:

| | yt-dlp | ffmpeg | Deno |
|---|---|---|---|
| Windows | yt-dlp.exe | yt-dlp's FFmpeg builds | Deno (x64) |
| macOS | yt-dlp_macos | martin-riedl.de builds (Apple silicon or Intel) | Deno (Apple silicon or Intel) |
| Linux | yt-dlp_linux (x86_64 or arm64) | yt-dlp's FFmpeg builds | Deno (x86_64 or arm64) |

Save only the videos that you have permission to save.

## Differences between systems

| Feature | Windows | macOS | Linux |
|---|---|---|---|
| Close button | Hides to the tray (optional) | Keeps running in the Dock (optional) | Keeps running, minimized (optional) |
| Start at login | Registry Run entry | Login item (LaunchAgent) | `~/.config/autostart` |
| System proxy | Windows settings, including scripts | Network settings (no configuration scripts) | `http_proxy`, `https_proxy`, `all_proxy`, `no_proxy` |
| Dial-up / VPN | Windows connections | Network settings VPNs (`scutil`) | NetworkManager VPNs (`nmcli`) |
| Sounds | `.wav` | `.wav`, `.aiff`, `.mp3`, `.m4a` | `.wav`, `.ogg`, `.oga` (PulseAudio/PipeWire) |

Settings and download lists live in `%APPDATA%\PelicanDown` (Windows), `~/Library/Application Support/Pelican Down` (macOS) or `~/.local/share/pelican-down` (Linux). Existing installations continue to use their previous data folder. A `portable.txt` file beside the program keeps them in a `PelicanDownData` folder next to it instead.

## Website

`website/` is the app's static website (plain HTML, CSS and a little JavaScript; nothing to build).
Its download buttons find the latest release's files for the visitor's system. Publish it with
any static host, or GitHub Pages through a small Pages workflow that uploads the `website/`
folder (Pages itself only offers the root or `docs/` folders).

## Build from source

You need [Rust](https://rustup.rs) (stable).

```sh
cargo build --release      # the program: target/release/pelican-down
cargo test                 # the tests
```

On Linux, install the build packages first (Ubuntu: `libgtk-3-dev libxkbcommon-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev`).

### Packages

| System | Command | Needs |
|---|---|---|
| Windows | `packaging/windows/package.ps1 -Arch x64` | WiX |
| macOS | `bash packaging/macos/package.sh --arch universal` | Xcode command line tools |
| Linux | `bash packaging/linux/package.sh` | nfpm (deb, rpm); appimagetool is fetched |

Packages are written to `dist/`. From a Mac you can also cross-build the Windows program (`mingw-w64`) and the Linux programs (`zig` with `cargo-zigbuild`); `PELICAN_DOWN_ARCH` and `PELICAN_DOWN_BIN` let the Linux packager wrap such a program.

### Releases

Raise `version` in `Cargo.toml`, push, then push a matching tag (for example `git tag v1.0.2 && git push origin v1.0.2`). The Release workflow builds every package on Windows, macOS and Linux and publishes them on the Releases page.
