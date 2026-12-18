# arm-gui

A desktop front-end for [arm](https://github.com/nirwin81/arm), the command-line tool that inspects, compares and converts the ratings stored in audio files. It runs on Linux, Windows and macOS. It is written in Rust with a Qt 6 / QML interface (via [cxx-qt](https://github.com/KDAB/cxx-qt)).

![arm-gui showing the ratings found in a music folder](docs/screenshots/results.png)

## Installing

Download the package for your system from the GitHub Releases page. Each one adds arm-gui to your application menu with its icon, and includes arm.

| System | Package | How to install |
|---|---|---|
| Any Linux (recommended) | `arm-gui-<version>-x86_64.flatpak` | Open it with your software centre (e.g. Discover), or run `flatpak install arm-gui-<version>-x86_64.flatpak` |
| Debian 13+, Ubuntu 25.04+ | `arm-gui_<version>-1_amd64.deb` | `sudo apt install ./arm-gui_<version>-1_amd64.deb` |
| Fedora 43+ | `arm-gui-<version>-1.x86_64.rpm` | `sudo dnf install ./arm-gui-<version>-1.x86_64.rpm` |
| Any Linux, no install | `arm-gui-<version>-x86_64.AppImage` | Make it executable and run it |
| Windows | `arm-gui-<version>-x86_64.msi` | Run it; arm-gui appears in the Start Menu |
| Windows, no install | `arm-gui-<version>-x86_64-windows.zip` | Unzip and run `arm-gui.exe` |
| macOS (Apple Silicon) | `arm-gui-<version>-macos-arm64.dmg` | Drag arm-gui to Applications |

The `.deb` and `.rpm` use your distribution's Qt, which must be 6.8 or newer. On older releases, such as Ubuntu 24.04, use the Flatpak or the AppImage. The installers are not code-signed, so Windows and macOS show a warning the first time.

The Flatpak can read and change music anywhere in your home folder and on drives under `/media`, `/run/media` and `/mnt`.

## What it does

- **Builds the command for you.** Choose a file, or tick any number of folders in a folder tree (or drop them onto the window), then choose what to do:
  - check every file's ratings (`-c`)
  - list only files whose ratings disagree (`-cd`)
  - write ratings to another location (`-w`), optionally reading from one location only (`-sr`), either one location for all file types or a location per file type, saving to another folder (`-dd`/`-dr`), or as a test run (`-t`)

  Option combinations arm would reject are explained inline, and Run stays disabled until they're fixed. The exact command is shown and can be copied.
- **Is careful with your files.** Turning on writing also turns on *Test run*. A run that would change original files in place asks for confirmation first, and offers a test run instead.
- **Shows results clearly.**
  - **Results:** one row per file with status badges (Rated, No rating, Differs, Written, Would write, Skipped, Unreadable, …) and star ratings. Click a row to see every rating location, its raw value, the player that probably set it, and the integrity-check steps. You can filter by text or by status.
  - **Summary:** arm's summary as a table, with a coloured exit-code banner.
  - **Output:** arm's raw output, streamed live. You can copy or save it.
  - **Locations:** the numbered rating locations (`arm -l`).

## Where arm comes from

The release packages include a copy of arm. arm-gui looks for arm in this order:

1. the path set in **Settings** (a file, or the folder that contains it)
2. the bundled copy: next to `arm-gui` (Windows, macOS, AppImage, Flatpak), in `/usr/lib/arm-gui/` (`.deb`) or `/usr/libexec/arm-gui/` (`.rpm`), or `bundle/bin/arm` in a development checkout
3. every folder on `PATH`
4. `~/.local/bin`, `~/.cargo/bin`, `/usr/local/bin`, `/opt/homebrew/bin`, `/usr/bin`, `%ProgramFiles%\arm`

The bundled arm version is pinned in [scripts/arm-version.txt](scripts/arm-version.txt).

## Building

Requirements: Rust (stable), a C++ compiler, and Qt 6 with Qt Quick / Qt Quick Controls. cxx-qt finds Qt through `qmake` on `PATH`, or through the `QMAKE` environment variable.

On Debian / Ubuntu:

```
sudo apt install qt6-base-dev qt6-declarative-dev qml6-module-qtquick qml6-module-qtquick-controls \
  qml6-module-qtquick-layouts qml6-module-qtquick-dialogs qml6-module-qtquick-templates \
  qml6-module-qtqml-workerscript qml6-module-qtcore
```

Then:

```
cargo test
cargo build --release
scripts/fetch-arm.sh          # optional: build the pinned arm into bundle/bin
target/release/arm-gui
```

On Windows, use `scripts\fetch-arm.ps1`.

When running a build from a source checkout on Linux, run `scripts/install-desktop.sh` once to add it to the application menu and give it its icon in the taskbar. On Wayland (e.g. KDE Plasma), the taskbar takes the icon from the installed `io.github.nirwin81.ArmGui.desktop` file; without one, it shows a placeholder. `scripts/install-desktop.sh --uninstall` removes it. The packages don't need this.

### Packages

[.github/workflows/build.yml](.github/workflows/build.yml) builds and tests on all three platforms, builds every package listed under [Installing](#installing), and installs and starts each Linux package and the MSI as a test. Pushing a tag `v<version>` also publishes a GitHub release with every package attached. The tag must match `Cargo.toml` and have a `<release>` entry in the metainfo file.

To build them yourself:
- **`.deb` / `.rpm`:** run `scripts/package-linux.sh deb|rpm` in a Debian 13 or Fedora 43 container. The comments at the top of the script give a `docker run` example. The script also installs the package and starts it headless as a test.
- **Flatpak:** `packaging/flatpak/io.github.nirwin81.ArmGui.yml`. The comments at its top explain how to build it and how to regenerate the crate source lists (`scripts/flatpak-cargo-sources.py`) when a `Cargo.lock` changes.
- **Windows MSI:** `packaging/windows/arm-gui.wxs` (WiX 5).

The app id `io.github.nirwin81.ArmGui` is used for the desktop file, icons, AppStream metadata (`packaging/linux/`) and Flatpak. It must stay the same across releases.

## Development notes

- Source layout:
  - `src/args.rs`: options → arm arguments, plus validation that mirrors arm's rules
  - `src/parser.rs`: parses arm's output (fixtures in `tests/fixtures`, captured from real runs on `tests/audio`)
  - `src/runner.rs`: runs arm in the background
  - `src/locator.rs`: finds arm
  - `src/bridge.rs`: the `ArmController` QObject
  - `src/cpp/foldertreemodel.*`: the folder tree with tickboxes used to choose source folders
  - `qml/`: the UI
- Icons: `resources/arm-gui.png` (in-app logo and window icon) and `packaging/icons/` (`.png` for Linux, `.ico` embedded in the Windows exe, `.icns` for the macOS bundle) are generated from the logo artwork by `python3 scripts/make-icons.py <logo.png>` (needs Pillow).
- Headless self-test and screenshot:

  ```
  QT_QPA_PLATFORM=offscreen ARM_GUI_SCREENSHOT=shot.png ARM_GUI_SOURCE=$PWD/tests/audio \
    [ARM_GUI_MODE=cd|write|folders] [ARM_GUI_TAB=0..3] [ARM_GUI_EXPAND=1] target/debug/arm-gui
  ```

  This runs a check on the source, saves a screenshot of the window, and exits. `ARM_GUI_SOURCE` may list several folders separated by `;`. `ARM_GUI_MODE=folders` captures the folder-tree dialog instead (its contents only, without the dialog's background).

## License

GPL-3.0-or-later, the same as arm, which is redistributed in the packages. See [LICENSE](LICENSE).
