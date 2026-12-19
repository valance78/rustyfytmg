# RustyFytmg

A fast, native task manager for Windows written in Rust, with **six selectable UI styles**. It covers the main functions of Windows Task Manager — Processes, Performance, App history, Startup apps, Users, Details and Services — and adds a Settings page.

Sampling runs on a background thread using PDH performance counters and Win32 APIs, so the interface stays responsive while tables and graphs update.

> **Platform note:** the Windows build uses native Win32 APIs. On Linux and other operating systems the same code builds with a deterministic **demo backend** so the UI can be previewed; those builds show a "Demo data" banner and do not monitor the real system.

## Highlights

- **Processes** with CPU, memory, disk, network, GPU, threads, status and publisher columns; app/background grouping; search; sorting; context actions.
- **Performance** graphs for CPU, memory, disks, network adapters and GPU, plus statistics and per-logical-processor graphs.
- **App history** for windowed apps observed since launch: CPU time, disk I/O, peak memory and running state.
- **Startup apps** from the Run registry keys and Startup folders for the current user and all users, with enable/disable toggles.
- **Users** with session state, CPU, memory, disk, network and sign-off/disconnect actions.
- **Details** with full command line, PID, session, priority, affinity, efficiency mode, dump creation and file location.
- **Services** with status filters, start/stop/pause/resume/restart, startup type changes and a shortcut to `services.msc`.
- **Settings** for interface style, update speed, default page and window/table behavior.
- **Run new task** with an optional administrator privilege checkbox.
- **Per-user installer** that needs no administrator rights, with Start Menu shortcuts for every UI style.
- **Keyboard shortcuts:** `F5` refresh, `Ctrl+N` run new task, `Ctrl+1`…`Ctrl+8` switch page, `Esc` close a dialog.

## Interface styles

Open **Settings** or use the style picker in the header to switch styles at any time. The choice is saved for the next launch. You can also start in a specific style with `--ui=<style>`.

| ID | Name | Look |
| --- | --- | --- |
| `classic` | Classic | Dense, familiar Windows-style layout with a menu bar and tabs. |
| `fluent` | Fluent | Windows 11 look: rounded cards, soft surfaces and pill tabs (default). |
| `dashboard` | Dashboard | Dark control room with a left rail and large resource tiles. |
| `compact` | Compact | Maximum data density for small screens and large process lists. |
| `sidebar` | Sidebar | Slate sidebar navigation with teal accents and roomy tables. |
| `focus` | Focus | Light, airy layout with large graphs and calm typography. |

The installer creates a **UI Styles** subfolder in the Start Menu with one shortcut per style.

## Install on Windows

The ready-to-use installer is in [`dist/`](dist):

- `dist/RustyFytmg-Setup-1.0.0.exe` — setup wizard for Windows
- `dist/rustyfytmg.exe` — standalone application binary

Run `RustyFytmg-Setup-1.0.0.exe` and follow the wizard:

1. Accept the MIT License.
2. Choose components: the app (required), an optional Desktop shortcut, and optional Start Menu shortcuts for all six UI styles.
3. Choose the install folder. The default is `%LOCALAPPDATA%\Programs\RustyFytmg`, which installs for the current user only and needs no administrator rights.
4. Choose a Start Menu folder and install.

The installer creates:

- Start Menu shortcuts: **RustyFytmg**, **Uninstall RustyFytmg**, and (if selected) six shortcuts under **RustyFytmg → UI Styles**.
- An optional Desktop shortcut (selected by default).
- An entry in Windows **Settings → Apps → Installed apps** (Add/Remove Programs) for the current user.
- An uninstaller at `uninstall.exe` in the install folder. Uninstall removes shortcuts, registry entries and installed files, and leaves the folder if other files were added to it.

> **Verification caveat:** the Windows executable and installer were cross-compiled in a Linux workspace. Their contents were inspected, but they have **not** been run on a real Windows machine yet. Please test the installer on Windows before distributing it widely. See [Verification status](#verification-status).

## Pages and actions

### Processes

- Summary tiles for CPU, memory, disk, network and GPU.
- Processes grouped into **Apps**, **Background processes** and **Windows processes**.
- Sortable columns: Name, PID, Status, CPU, Memory, Disk, Network, GPU, and optional Threads (Settings → Show more details).
- Search by name, PID, publisher or path.
- Toolbar actions for the selected process: **End task**, **Switch to**, **Run new task**, refresh and style picker.
- Context menu: Switch to, End task, Efficiency mode, Create dump file, Go to details, Go to service(s), Open file location, Properties, Copy path, Copy full account name.
- Show or hide the optional Threads column with Settings → Show more details.

### Performance

- Resource list for CPU, Memory, each disk, each network adapter and GPU, with mini sparklines.
- Large history graph with hover readout, time axis and automatic scaling.
- Statistics card and per-logical-processor utilization graphs for CPU.
- Memory composition, disk activity, network throughput and GPU memory statistics where available.

### App history

- Windowed apps observed since RustyFytmg started, with CPU time, disk read/write and peak working set.
- Running/Closed state, search, sorting, **Clear history**, **Switch to**, **End task**, **Go to details**, open file location and copy path.

### Startup apps

- Entries from `HKCU`/`HKLM` Run keys (32-bit and 64-bit views) and Startup folders for the current user and all users.
- Name, publisher, status, heuristic impact, location and command.
- **Enable/Disable**, open file location, copy command/location, refresh and search.

### Users

- Session tiles and a table with user, session ID, state, CPU, memory, disk and network.
- **Sign off** and **Disconnect** (with confirmation).

### Details

- Flat process table with searchable rows and sortable columns; extra PID, Session, Priority, Threads, Handles, Disk and GPU columns depend on the Show more details setting.
- Context menu: End task, End process tree, Set priority, Set affinity, Efficiency mode, Create dump file, Go to service(s), Open file location, Properties, Copy PID, Copy path, Copy full command line.

### Services

- All services from the Service Control Manager with status, startup type, log-on account and description.
- Filter by Running / Stopped; search; **Start**, **Stop**, **Pause**, **Resume**, **Restart**, **Startup type** (Automatic, Automatic (Delayed Start), Manual, Disabled).
- **Open Services** launches `services.msc`; copy service name and copy PID.

### Settings

- Style picker with previews for all six variants.
- Update speed: High (0.5 s), Normal (1 s), Low (2 s), Paused, plus Refresh now (F5).
- Default start page; "Use current page as default".
- Behavior: Always on top, Minimize on use, Confirm before ending tasks, Show full account name, Show more details.
- About and Reset all settings.

## Command line

```
rustyfytmg.exe [OPTIONS]

OPTIONS:
    --ui <STYLE>       classic, fluent, dashboard, compact, sidebar, focus
    --page <PAGE>      processes, performance, app-history, startup, users,
                       details, services, settings
    --speed <SPEED>    high, normal, low, paused
    -V, --version      Print the version and exit
    -h, --help         Print this help and exit
```

Both `--ui fluent` and `--ui=fluent` forms are accepted. Unknown options or values print an error and exit with status 2.

## Settings file

Settings are saved automatically when changed.

- Windows: `%APPDATA%\RustyFytmg\settings.conf`
- Other systems (demo builds): `$HOME/.config/rustyfytmg/settings.conf`

Keys: `ui`, `default_page`, `update_speed`, `always_on_top`, `minimize_on_use`, `show_full_account`, `show_more_details`, `confirm_end_task`.

## Build from source

### Prerequisites (Linux → Windows cross-compile)

Tested with Rust 1.100.1 and NSIS 3.09 on Debian/Ubuntu:

```bash
rustup target add x86_64-pc-windows-gnu
sudo apt install gcc-mingw-w64-x86-64 nsis
```

`build.rs` embeds the application icon and manifest with `winresource`; MinGW `windres` is used for the GNU target. NSIS builds the installer with the MUI2 interface, `welcome.bmp` and `header.bmp`.

### Build the Windows executable

```bash
bash scripts/build-windows.sh
```

This runs `cargo build --release --target x86_64-pc-windows-gnu` and copies the binary to `dist/rustyfytmg.exe`. The release profile uses thin LTO, `panic = "abort"` and symbol stripping.

### Build the installer

```bash
bash scripts/build-installer.sh
```

This runs `makensis installer/rustyfytmg.nsi` and writes `dist/RustyFytmg-Setup-1.0.0.exe`. If the Windows binary is missing, the script builds it first. The installer version in `installer/rustyfytmg.nsi` (`APP_VERSION`) must match `version` in `Cargo.toml`.

### Preview the UI on Linux (demo backend)

```bash
cargo run -- --ui fluent --page processes
```

The UI needs a graphical session with OpenGL (X11 or Wayland). On a headless machine it can run under Xvfb with software rendering; `libxkbcommon-x11-0`, `libegl1` and `libgl1-mesa-dri` were required in this workspace.

### Tests and checks

```bash
cargo check
cargo check --target x86_64-pc-windows-gnu
cargo test
```

`cargo test` runs the settings parse/serialize tests. The rest of the verification was manual: cross-compilation, release build, installer creation and a visual pass over the Linux demo UI.

### Native Windows build

On Windows with the MSVC toolchain, `cargo build --release` is the expected native path and uses the same sources; this path was **not** tested in this workspace. The GNU cross-build above is the tested path.

## Architecture

```
src/
  main.rs              CLI parsing, eframe setup, window/icon
  model.rs             Snapshot, process/service/session types, Action enum, UiVariant, Page
  config.rs            Settings, load/save, unit tests
  sampler.rs           Background sampling thread, refresh/speed commands, notice queue
  format.rs            Byte/rate/percentage/time formatting helpers
  app.rs               App state, shell layouts, dialogs, shortcuts, actions
  app/
    processes.rs       Processes page
    performance.rs     Performance page and graph panels
    details.rs         Details page
    system.rs          App history, Startup apps, Users, Services
    settings.rs        Settings page and style cards
  platform/
    mod.rs             Backend trait and platform selection
    windows.rs         Native Windows backend (PDH, ToolHelp, SCM, registry, WTS, ...)
    fallback.rs        Deterministic demo backend for non-Windows builds
  ui/
    theme.rs           Six themes and layout kinds
    widgets.rs         Tables helpers, charts, stat tiles, search boxes, pills
    mod.rs             Shared UI exports
assets/                icon.ico, icon.png, icon_64.rgba, app.manifest
installer/             rustyfytmg.nsi, welcome.bmp, header.bmp
scripts/               make_icon.py, build-windows.sh, build-installer.sh
dist/                  built Windows executable and installer
```

The UI thread never calls blocking Win32 APIs directly: `Sampler` collects a fresh `Snapshot` in the background, and actions are queued to the backend thread, which applies them and takes a fresh sample.

## Known limitations

RustyFytmg aims to cover the main Task Manager workflows, but it is not a byte-for-byte clone. Notable gaps:

- **Per-process network usage** is not collected (the Windows Task Manager network column relies on APIs that are not publicly documented for this use). The Network column shows a dash/zero, while the Performance page and Processes tile show total adapter throughput from IP Helper.
- **App history** only covers top-level windowed processes observed while RustyFytmg is running since its last launch. There is no persistent history across restarts, and there are no network or tile-usage metrics. "Clear history" resets the in-memory counters.
- **Startup impact** is a heuristic based on entry properties, not Windows' official startup impact measurement. Task Scheduler entries and packaged/MSIX startup tasks are not included.
- **Wait chain analysis** is not implemented.
- **Efficiency mode** is best-effort and depends on Windows version, process state and privileges. Protected and critical system processes are refused by Windows and reported as errors.
- **Services** do not have full property sheets (dependencies, recovery, log-on changes); start type and basic state control are provided. Many operations require an elevated launch ("Run as administrator").
- **Users** supports Sign off and Disconnect only; sending messages or switching user sessions is not implemented.
- **GPU statistics** depend on Windows PDH GPU Engine counters. Some systems report N/A for GPU data or per-adapter values.
- **Some columns or counters may be unavailable** for protected processes, 32-bit processes on 64-bit Windows, or standard-user sessions; the UI shows a dash or an access-denied notice instead of failing.
- **Linux/macOS builds are previews only**: the demo backend uses fixed generated data and simulated action results. It is not a system monitor.

## Verification status

Checked in this workspace:

- `cargo check` and `cargo check --target x86_64-pc-windows-gnu` pass.
- `cargo test` passes (2 settings tests).
- Windows release build succeeded: `target/x86_64-pc-windows-gnu/release/rustyfytmg.exe` (~5.1 MB), copied to `dist/rustyfytmg.exe`.
- NSIS installer built: `dist/RustyFytmg-Setup-1.0.0.exe` (~2.1 MB). `file` and `7z l` confirm it is an NSIS 3 Unicode installer containing `rustyfytmg.exe`, `LICENSE.txt`, an uninstaller and the MUI bitmaps.
- CLI checks (`--help`, `--version`, invalid `--ui`) behave as expected on Linux.
- The Linux demo build was run under Xvfb and inspected across all six styles and all eight pages; layout and missing-glyph issues found during that pass were fixed. The Classic Help → Keyboard shortcuts dialog and the Performance page core tiles were also exercised in the preview.

Not checked:

- The Windows `.exe` and installer were **not executed on Windows** in this environment; no Windows VM or Wine was available. Runtime behavior of Win32 calls, shortcuts, registry entries and uninstall is therefore unverified on Windows.
- No automated Windows UI or integration tests exist yet.
- HiDPI scaling, multiple monitors and very small window sizes were not visually tested.

## License

MIT. See [LICENSE](LICENSE).
