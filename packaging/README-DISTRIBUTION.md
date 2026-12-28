# Linux distribution

## Release assets

A tag such as `v0.1.0` triggers `.github/workflows/release.yml`. It builds:

- Debian packages (`.deb`) for amd64 and arm64;
- RPM packages (`.rpm`) for amd64 and arm64;
- portable `.tar.gz` archives for amd64 and arm64;
- an x86_64 AppImage wrapper.

The release packages do not contain Vosk speech models, `libvosk.so`, caches or personal data. The application downloads the Vosk runtime and a selected speech model only after the user explicitly requests a model download in Settings → Models. Automatic startup is disabled by default and is opt-in in Settings.

## Local package build

```bash
./packaging/stage.sh
NFPM_ARCH=amd64 VERSION=0.1.0 nfpm package --config packaging/nfpm.yaml --packager deb --target build/
NFPM_ARCH=amd64 VERSION=0.1.0 nfpm package --config packaging/nfpm.yaml --packager rpm --target build/
```

For the AppImage, install `appimagetool`, Cargo and the native build dependencies, then run `./packaging/build-appimage.sh x86_64`.

## AppImage limitation

The current AppImage bundles Voxora's own files but is not fully self-contained: GTK4, libadwaita, PyGObject, audio support and text-injection tools are provided by the host system. The `.deb`/`.rpm` packages are the recommended route for desktop users because the package manager can resolve declared system dependencies.
