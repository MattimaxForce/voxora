<p align="center">
  <img src="data/icons/Voxtora_banner.jpeg" width="96" height="96" alt="Voxora logo" />
</p>

<h1 align="center">Voxora</h1>

<p align="center"><strong>Your voice. Everywhere.</strong><br/>Open-source, offline-first voice dictation for Linux.</p>

Voxora lets you dictate into the focused text field using a global keyboard shortcut and a compact floating microphone panel. Speech recognition runs locally: no cloud account and no audio upload. The source code is available under the MIT license.

**Looking for the Italian documentation?** See [README.it.md](README.it.md).

## Download and install

Open [GitHub Releases](https://github.com/MattimaxForce/voxora/releases/latest) and download the package matching your Linux distribution and CPU architecture.

| Release asset | Supported systems | How to install |
|---|---|---|
| `.deb` | Ubuntu, Debian, Linux Mint and derivatives (amd64, arm64) | Open with the software installer, or run `sudo apt install ./voxora*.deb` |
| `.rpm` | Fedora, openSUSE and RPM-based distributions (amd64, arm64) | Open with the software installer, or run `sudo dnf install ./voxora*.rpm` |
| `.AppImage` | x86_64 Linux desktops | Make executable and run; see the runtime note below |
| `.tar.gz` | Manual/user-local installation (amd64, arm64) | Extract and run `./install.sh` |

Choose **amd64** for most Intel/AMD 64-bit PCs and **arm64** for 64-bit ARM devices. The AppImage is currently built for x86_64 only.

### First launch

1. Launch **Voxora** from your applications menu.
2. Open **Models** in Settings.
3. Select a language and a model, then explicitly press **Download**.
4. Once downloaded, speech recognition works offline.
5. Use the default shortcut **Super + Alt + H** to show or hide the dictation panel.

**No speech model is downloaded during installation or first launch.** Models and the Vosk runtime library are downloaded only after the user selects a model and confirms the download.

### Optional automatic startup

Automatic startup is disabled by default. Enable **Start in background on login** in Settings → General only if you want Voxora to start with your desktop session. You can turn it off at any time.

## Features

- Offline speech recognition powered by Vosk.
- Lightweight Rust engine and GTK4/libadwaita interface.
- Compact floating dictation panel with an animated microphone.
- Configurable global shortcut.
- Direct text injection using `ydotool` on Wayland and `xdotool` on X11.
- Optional language models, downloaded on demand.
- Configurable microphone, theme, language and startup behavior.

## Compatibility and known requirements

Voxora targets Linux desktop sessions using GTK4, libadwaita and ALSA/PipeWire. Text injection depends on the display server:

- **Wayland:** requires `ydotool` and access to `/dev/uinput`. Some distributions require an administrator to configure permissions and the user to log in again.
- **X11:** uses `xdotool`.

**AppImage runtime note:** the current AppImage bundles Voxora's own files but relies on GTK4, libadwaita, PyGObject and input/audio components supplied by the host distribution. For the simplest supported installation on Ubuntu/Debian, use the `.deb` package.

## Build from source

On Ubuntu/Debian, install the build and runtime dependencies:

```bash
sudo apt update
sudo apt install build-essential pkg-config libasound2-dev \
  python3 python3-gi gir1.2-gtk-4.0 gir1.2-adw-1 cargo rustc
```

Build and run the engine:

```bash
cargo build --locked --release
./target/release/voxora-engine settings
```

Run checks:

```bash
cargo fmt --all -- --check
cargo test --locked
python3 -m unittest discover -s tests -v
python3 -m py_compile ui/*.py
bash -n packaging/*.sh
```

## Automated releases

Pushing a version tag such as `v0.1.0` triggers GitHub Actions. The workflow builds Debian and RPM packages for amd64 and arm64, portable tarballs for both architectures, and an x86_64 AppImage, then attaches the generated files to the GitHub Release. The workflow does not include speech models in any package.

Before the first push, replace `OWNER` in `Cargo.toml` and the release links in this README with your GitHub username or organization.

See [packaging/README-DISTRIBUTION.md](packaging/README-DISTRIBUTION.md) for packaging details.

## Contributing

Bug reports, feature requests and pull requests are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) before submitting changes.

## Privacy

Audio recognition runs locally. Voxora does not send microphone audio to a cloud service and does not require an account. Model and runtime downloads happen only after the user explicitly requests them.

## License

MIT. See [LICENSE](LICENSE).
