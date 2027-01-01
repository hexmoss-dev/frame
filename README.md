# Frame

The picture viewer of the Meridian desktop, written in Rust on `meridian-toolkit`.

![Frame showing a mountain lake photograph with translucent floating controls](data/screenshots/picture-view.png)

## What it does

- Shows one picture at a time and steps through the others in its folder in natural name order, reading adjacent pictures ahead.
- Decodes PNG, JPEG, GIF, WebP, TIFF, BMP, ICO, JPEG XL, and SVG (including animated GIF, WebP, and PNG), plus HEIC and AVIF with transparency when `libde265` and `libdav1d` are installed, inside the sandboxed `meridian-picture-loader` helper.
- Decodes at the displayed size and reloads at full resolution on zoom, with scroll-wheel, pinch, drag-to-pan, swipe-to-step, double-tap fit/actual toggle, and double-click fullscreen with auto-hiding chrome.
- Opens pictures and folders from the command line, file chooser, or drag-and-drop.
- Shows dimensions, file size, dates, folder, and EXIF camera metadata on demand in the details sidebar (`F8`).
- Losslessly rotates and flips JPEG, PNG, and TIFF via EXIF orientation and HEIC/AVIF via container transform properties, alongside Move to Trash with Undo, Copy, Open With, and Set as Wallpaper.

> [!NOTE]
> Frame runs natively on Wayland and requires a Vulkan loader and `meridian-picture-loader`.

## Packages

Fedora 44, 45, and Rawhide, from [Copr](https://copr.fedorainfracloud.org/coprs/sachesi/meridian/):

    sudo dnf copr enable sachesi/meridian
    sudo dnf install frame

openSUSE Tumbleweed and Slowroll, from [OBS](https://build.opensuse.org/project/show/home:sachesi:meridian) (replace `openSUSE_Tumbleweed` with `openSUSE_Slowroll` for Slowroll, or `openSUSE_Factory_ARM` on aarch64):

    sudo zypper addrepo https://download.opensuse.org/repositories/home:/sachesi:/meridian/openSUSE_Tumbleweed/home:sachesi:meridian.repo
    sudo zypper refresh
    sudo zypper install frame

Arch Linux, from the AUR package [meridian-frame](https://aur.archlinux.org/packages/meridian-frame):

    git clone https://aur.archlinux.org/meridian-frame.git
    cd meridian-frame
    makepkg -si

Vendored source archives and checksums are attached to each [release](https://github.com/hexmoss-dev/frame/releases).

## Building

    just build
    sudo just install                   # prefix /usr/local
    just prefix=$HOME/.local build install
    just set-default                    # once, per user

Building requires Rust 1.92 or newer, `just`, `gcc`, and development packages for `fontconfig`, `wayland-client`, and `xkbcommon`. [docs/installing.md](docs/installing.md) covers dependencies, staging with `DESTDIR`, and removal.

## Documentation

- [Installing](docs/installing.md)
- [Using Frame](docs/usage.md)
- [Contributing](CONTRIBUTING.md)

The interface is available in English, Russian, and Ukrainian.

Frame is free software under the GNU General Public License, version 3 or later; see [LICENSE](LICENSE).
