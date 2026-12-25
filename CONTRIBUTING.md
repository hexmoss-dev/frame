# Contributing

Bugs and ideas go to the [issue tracker](https://github.com/hexmoss-dev/frame/issues).

Before a change goes in:

- `just check` and `just test` pass. CI runs both on Fedora 44, along with `rpmlint` on the Fedora spec and `cargo deny check` on dependencies, for every push and pull request.
- Commit messages follow [Conventional Commits](https://www.conventionalcommits.org/): `fix:`, `feat:`, `perf:`, `docs:`, and so on, with a subject that says what changed for someone using Frame.
- Every string the user sees goes through `tr!` backed by Fluent catalogs in `locale/<lang>/frame.ftl`. `just test` checks catalog parity and variable sets across languages, so a change that adds strings brings their translations along.
- Behavior described in `docs/` changes with the code that implements it.

## Where things are

    src/main.rs               program entry point and launch target handling
    src/app.rs                application state, message dispatch, and error types
    src/app/actions.rs        folder listing, file dialog, trash, wallpaper, and turn actions
    src/app/decode.rs         picture decoding, high-resolution reloads, and metadata reads
    src/app/input.rs          pointer, gesture, zoom, placement, and window state handling
    src/app/view.rs           toolbar, picture room, details sidebar, and window menu
    src/decoded.rs            decoded picture frames, animation timing, and resolution state
    src/details.rs            file metadata and EXIF camera/exposure extraction
    src/folder.rs             supported picture extensions and natural name ordering
    src/i18n.rs               Fluent catalog loading and the tr! macro
    src/openers.rs            desktop application lookup for the Open With menu
    src/orientation.rs        lossless EXIF orientation writes for JPEG, PNG, and TIFF
    src/orientation/heif.rs   container transform updates for HEIC and AVIF
    src/zoom.rs               fit, actual-size, pan, and zoom math
    src/app/tests.rs          application unit and UI tests
    tests/catalog.rs          Fluent catalog key and variable parity checks

Frame runs on `meridian-toolkit` and decodes pictures through `meridian-picture-loader`, a separate sandboxed helper process per file that cannot open arbitrary paths or reach the network. Pictures decode at their displayed size first and reload at full resolution when zoomed in, while adjacent pictures in the folder are decoded ahead.

## Running

    just run [PATH]     # debug build, uninstalled, with translations and icons from this tree
    just check          # rustfmt, clippy -D warnings, desktop and metainfo validation
    just test           # unit, UI, and catalog parity tests (uses meridian-picture-loader)
    just deny           # advisories, licenses, and sources of dependencies
    just build          # release build
    just clean          # remove build artifacts

Warnings go to stderr; set `RUST_LOG=debug` for verbose logging. Set `MERIDIAN_PICTURE_LOADER` to point Frame at an uninstalled `meridian-picture-loader` binary during development.

## Localization

User-visible strings go through `tr!` from `src/i18n.rs`, backed by `meridian-i18n` and the Fluent catalogs in `locale/<lang>/frame.ftl`. English (`locale/en-US/frame.ftl`) is compiled into the binary as the fallback; other languages are loaded at runtime from `locale/<lang>/frame.ftl` under the XDG data folders. Pass dynamic values as named variables (`tr!("toast-moved-to-trash", name = name)`) so translations can reorder them, and pass numeric counts directly so Fluent selects plural forms. Desktop entry and AppStream metadata translations live inline in `data/org.hexmoss.Frame.desktop` and `data/org.hexmoss.Frame.metainfo.xml`.
