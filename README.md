# Frame

The picture viewer of the Meridian desktop, written in Rust on `meridian-toolkit`.

Frame shows one picture at a time and steps through the others in its folder in
natural name order, sorting embedded numbers by value. Pictures decode at their
displayed size and reload at full resolution only when zoomed in, so folders of
large photos open and step quickly; adjacent pictures are read ahead. Animated
GIF, WebP, and PNG files play in place. Decoding runs in
`meridian-picture-loader`, a separate sandboxed process per file that cannot
open paths or access the network. Supported formats are PNG, JPEG, GIF, WebP,
TIFF, BMP, ICO, JPEG XL, and SVG, plus HEIC and AVIF (including transparency)
when `libde265` and `libdav1d` are installed.

Dropping a picture onto the window opens it alongside the other pictures in its
folder. Dropping a folder opens its first picture.

The scroll wheel, touchpad pinch, or touch gestures zoom around the pointer;
dragging pans a zoomed picture or swipes across a fitted picture to step to the
next one. Double-clicking or double-tapping toggles between fit-to-window and
actual size. In fullscreen mode, the toolbar and cursor hide while the pointer
rests.

Pressing F8, or choosing Show Details from the window menu, opens a sidebar
showing dimensions, file size, file dates, folder, and EXIF metadata (capture
date, camera, lens, and exposure). Metadata is read from disk only while the
sidebar is open.

Delete moves the current picture to the trash and advances to the next one, with
Undo in the toast to put it back. Ctrl+C copies the file URI to the clipboard.
Open With in the window menu lists other installed apps for the file's MIME
type, with user-preferred apps first. Set as Wallpaper sends the picture through
the desktop portal.

Rotating or flipping a JPEG, PNG, or TIFF updates the file's EXIF orientation
tag without re-encoding pixels. Rotating or flipping a HEIC or AVIF updates its
container transform properties along with its thumbnail, alpha plane, and EXIF
orientation.

## Installing

On Fedora, install from the `sachesi/meridian` Copr repository:

    sudo dnf copr enable sachesi/meridian
    sudo dnf install frame

## Building from source

    just build
    sudo just install                   # prefix /usr/local
    just prefix=$HOME/.local build install
    just set-default                    # once, per user

Building requires Rust 1.92 or newer, `just`, `gcc`, and development headers for
`fontconfig`, `wayland-client`, and `xkbcommon`. Running requires a Wayland
session, a Vulkan loader, and `meridian-picture-loader` (override the helper
path with `MERIDIAN_PICTURE_LOADER`). `just run` starts the debug build without
installing it, `just set-default` registers Frame for all supported image MIME
types, and `just uninstall` removes what `install` put in place with the same
prefix.

The interface is available in English and Ukrainian.

Licensed under GPL-3.0-or-later.
