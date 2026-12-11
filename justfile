# Frame build and install tasks.
#
#   just build
#   sudo just install              (prefix /usr/local)
#   just prefix=$HOME/.local install
#   just set-default               (once, per user)
#
# Frame runs the meridian-picture-loader installed with the desktop; set
# MERIDIAN_PICTURE_LOADER to use another binary.

set shell := ["bash", "-euo", "pipefail", "-c"]

app_id := "org.meridian.Frame"
prefix := env("PREFIX", "/usr/local")
destdir := env("DESTDIR", "")
bindir := destdir + prefix + "/bin"
datadir := destdir + prefix + "/share"
release := "target/release"
# The kinds of picture Frame opens, as its desktop file lists them.
mime_types := `sed -n 's/^MimeType=//p' data/org.meridian.Frame.desktop | tr ';' ' '`

default:
    @just --list

# Release build.
build:
    cargo build --release --locked

# Debug build.
build-debug:
    cargo build --locked

# Run the debug build uninstalled: just run [PATH]
run *args:
    cargo run --locked -- {{args}}

# Lints: rustfmt, clippy and the desktop file.
check:
    cargo fmt --check
    cargo clippy --all-targets --locked -- -D warnings
    desktop-file-validate data/{{app_id}}.desktop

# Unit tests, which read pictures through the loader.
test:
    cargo test --locked

# Install the release build. Does not build: run `just build` first.
install:
    @test -x {{release}}/frame || { echo "error: {{release}}/frame missing; run 'just build' first" >&2; exit 1; }
    install -Dm755 {{release}}/frame {{bindir}}/frame
    install -Dm644 data/{{app_id}}.desktop {{datadir}}/applications/{{app_id}}.desktop
    # A staged install (DESTDIR) leaves the cache to the package manager's triggers.
    [ -n "{{destdir}}" ] || update-desktop-database -q {{datadir}}/applications || true
    @echo "installed to {{prefix}}"

uninstall:
    rm -f {{bindir}}/frame {{datadir}}/applications/{{app_id}}.desktop
    update-desktop-database -q {{datadir}}/applications || true

# Make Frame the default for every kind of picture it opens, for the current user.
set-default:
    xdg-mime default {{app_id}}.desktop {{mime_types}}
    @echo "image/jpeg -> $(xdg-mime query default image/jpeg)"
