# Pfadfinder

A developer-focused macOS file browser built with Rust, GPUI and Laravel Rust.

![Pfadfinder browsing its own project folder with the benchmarks directory selected](docs/screenshots/project.png)

Find a project by typing a few letters, check its Git status, and open it in your preferred editor or terminal. Developer storage measures build and dependency folders such as Cargo’s `target`, `node_modules`, Python virtual environments and Xcode DerivedData. Sizes are logical bytes. Moving a folder to Trash also moves everything inside it.

<details>
<summary>See recursive search and quick actions</summary>

Press ⌘F and type `ext:rs in:src` to find Rust files in source directories.

![Search results showing 15 Rust files in the core and native crates](docs/screenshots/search.png)

Right-click a result or press ⌘K to open it in your editor, launch a terminal in its folder, or copy its path.

![Quick actions for conversion.rs with editor and terminal shortcuts](docs/screenshots/actions.png)

</details>

## Build and run

This is an experimental source build tested on Apple Silicon. Install rustup and Xcode with the macOS SDK. The first build needs several GB of temporary space for Rust dependencies.

```sh
./package.sh
open "target/Pfadfinder Native.app"
```

Run `cargo test --workspace --locked` for the standard tests. The packaging script signs locally by default. To preserve macOS permissions across rebuilds, set `PFADFINDER_SIGNING_IDENTITY` to your own Apple Development identity.

### Linux

The app also builds on Linux and runs in a Wayland session (X11 is not supported). Install libxkbcommon, Wayland and a Vulkan driver (on Arch: `libxkbcommon wayland vulkan-icd-loader` and your GPU's Vulkan driver), then run:

```sh
cargo run --release -p pfadfinder-native
```

To add Pfadfinder to the applications menu, with its name and icon in the dock and window switcher, run `./install-linux.sh`. It builds a release and installs it for your user under `~/.local`.

Where the desktop draws no title bar, such as on GNOME, Pfadfinder shows its own window buttons, in the order set in the desktop's settings.

On Linux, shortcuts use Ctrl instead of ⌘. Files open with `xdg-open`, Reveal uses the file manager's FileManager1 interface, Move to Trash uses `gio trash` (or `trash-put` from trash-cli), and image conversion needs ImageMagick (6 or 7). Terminals and editors are found by their executables in `PATH`. The catalog lives in `$XDG_DATA_HOME/pfadfinder` (default `~/.local/share/pfadfinder`).

## Local data

By default Pfadfinder scans ~/projects, ~/dev, ~/Developer, ~/Code and ~/src. To scan a different folder, choose it under Projects folder in Settings; Automatic goes back to the defaults. Pfadfinder runs Git status in discovered repositories. Use it with trusted workspaces. Project metadata, app preferences and recent visits live in a local SQLite database. macOS may ask for access when you visit protected folders.

## Using Pfadfinder

Open Settings with ⌘, or from the sidebar to choose a terminal and code editor. Pfadfinder lists supported apps installed in Applications or ~/Applications, plus system apps. Preferences are local to Pfadfinder Native. Search ⌘K by app name or type `terminal` or `editor`. A terminal opens the selected folder or a file’s parent directory. Editors receive the selected file or folder.

The app opens Projects. Use ⌘F to filter projects by name or stack, Return to browse a project, then ⌘F and `ext:rs in:src` to search recursively. Use the mouse Back and Forward buttons, toolbar arrows, or ⌘[ and ⌘] to navigate. Right-click a row to select it and open the ⌘K palette. ⌘K finds actions and indexed developer paths across projects. Use arrows and Return to choose. ⌘R refreshes the snapshot. Select Move to Trash in the command palette, or use ⌘Delete when the filter is empty. Confirm the full path before proceeding. Trashing a project moves its entire folder. Restore items through macOS Trash.

- `native/src/view.rs`, `browser.rs` and `palette.rs` implement the GPUI window, navigation and command palette.
- `native/src/catalog.rs` boots Laravel Rust and runs the migrations in `native/database/migrations`. The Project and Visit models read the SQLite catalog and recent history from `~/Library/Application Support/de.nick-friedrich.pfadfinder.native/catalog.sqlite`.
- `native/src/worker.rs` runs Tokio background jobs. Cached projects appear while the file index and Git snapshots rebuild. File paths for the palette stay in memory.

## Benchmarks

On an M4, Pfadfinder shows cached projects 229 ms after launch, updates palette results 28 ms after a keystroke and idles at 108 MiB, compared with 176 MiB for the earlier WebView prototype. See [benchmark notes](benchmarks/README.md) for methods and limits.

## License

MIT. The compass uses the Lucide icon under the [included license](icons/LICENSE-LUCIDE).
