%global app_id org.hexmoss.Frame
# Line-table debuginfo preserves -debuginfo/-debugsource packages with half the link memory.
%global rustflags_debuginfo 1

Name:           frame
# The release workflow and Copr set Version to the tag they build.
Version:        0.5.2
Release:        1%{?dist}
Summary:        Look at pictures

# Own crate: GPL-3.0-or-later.
# Statically linked dependency breakdown is installed in LICENSE.dependencies.
License:        (0BSD OR Apache-2.0 OR MIT) AND Apache-2.0 AND (Apache-2.0 OR Apache-2.0 WITH LLVM-exception OR MIT) AND (Apache-2.0 OR BSD-3-Clause) AND (Apache-2.0 OR GPL-2.0-only) AND (Apache-2.0 OR MIT) AND (Apache-2.0 OR MIT OR Zlib) AND BSD-2-Clause AND BSD-3-Clause AND GPL-3.0-or-later AND ISC AND MIT AND (MIT OR Unlicense) AND Unicode-3.0 AND Zlib
URL:            https://github.com/hexmoss-dev/frame
Source0:        %{url}/archive/refs/tags/v%{version}.tar.gz#/%{name}-%{version}.tar.gz
# Offline vendored crate sources produced for each tagged release.
Source1:        %{url}/releases/download/v%{version}/%{name}-%{version}-vendor.tar.xz

# Matches the architectures supported by the meridian runtime packages.
ExclusiveArch:  x86_64 aarch64 riscv64

BuildRequires:  appstream
BuildRequires:  cargo-rpm-macros >= 24
BuildRequires:  desktop-file-utils
BuildRequires:  gcc
BuildRequires:  rust >= 1.92
BuildRequires:  pkgconfig(fontconfig)
BuildRequires:  pkgconfig(wayland-client)
BuildRequires:  pkgconfig(xkbcommon)

# Frame runs in a meridian session and spawns meridian-picture-loader for
# sandboxed image decoding; ash loads libvulkan.so.1 dynamically at run time.
Requires:       meridian
Requires:       meridian-picture-loader%{?_isa}
Requires:       vulkan-loader%{?_isa}
Requires:       hicolor-icon-theme

# Optional software decoders loaded by meridian-picture-loader for AVIF and HEIC.
Recommends:     libdav1d%{?_isa}
Recommends:     libde265%{?_isa}

%description
Frame is the picture viewer of the Meridian desktop, written in Rust. It shows
one picture at a time and steps through the others in its folder in natural name
order, decoding every file in the sandboxed meridian-picture-loader process. It
supports PNG, JPEG, GIF, WebP, TIFF, BMP, ICO, JPEG XL, and SVG, plus HEIC and
AVIF when libde265 and libdav1d are installed, including animated GIF, WebP, and
PNG.

Pictures decode at display size and reload at full resolution on zoom, with
adjacent pictures read ahead. Frame includes a details sidebar for file and EXIF
camera metadata, lossless rotate and flip for JPEG, PNG, TIFF, HEIC, and AVIF,
trash with undo, clipboard file copy, Open With, and Set as Wallpaper.

%prep
%autosetup -n %{name}-%{version} -b 1
%cargo_prep -v vendor
# Upstream crates occasionally ship executable source files whose #![...]
# attributes trip brp-mangle-shebangs when copied into debugsource.
find vendor -type f \( -name '*.rs' -o -name '*.c' -o -name '*.h' \) -perm /111 -exec chmod -x {} +

%build
%{cargo_build}

%cargo_license_summary
%{cargo_license} > LICENSE.dependencies
%cargo_vendor_manifest
chmod 0644 LICENSE.dependencies cargo-vendor.txt

%install
install -Dpm 0755 target/rpm/frame %{buildroot}%{_bindir}/frame

install -Dpm 0644 data/%{app_id}.desktop \
  %{buildroot}%{_datadir}/applications/%{app_id}.desktop
install -Dpm 0644 data/%{app_id}.metainfo.xml \
  %{buildroot}%{_metainfodir}/%{app_id}.metainfo.xml
install -Dpm 0644 data/icons/hicolor/scalable/apps/%{app_id}.svg \
  %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/%{app_id}.svg
install -Dpm 0644 data/icons/hicolor/symbolic/apps/%{app_id}-symbolic.svg \
  %{buildroot}%{_datadir}/icons/hicolor/symbolic/apps/%{app_id}-symbolic.svg

# English strings are compiled in; tag runtime Fluent catalogs with %%lang.
: > %{name}.lang
for catalog in locale/*/frame.ftl; do
  lang=$(basename "$(dirname "$catalog")")
  [ "$lang" = "en-US" ] && continue
  rpm_lang="${lang//-/_}"
  install -Dpm 0644 "$catalog" "%{buildroot}%{_datadir}/locale/${lang}/frame.ftl"
  echo "%%lang(${rpm_lang}) %{_datadir}/locale/${lang}/frame.ftl" >> %{name}.lang
done
sort -u -o %{name}.lang %{name}.lang
# Clear inherited setgid or default ACL bits on staged directories.
find %{buildroot} -type d -exec chmod 00755 {} +

%check
desktop-file-validate %{buildroot}%{_datadir}/applications/%{app_id}.desktop
appstreamcli validate --no-net --pedantic %{buildroot}%{_metainfodir}/%{app_id}.metainfo.xml
test -x %{buildroot}%{_bindir}/frame

%files -f %{name}.lang
%license LICENSE
%license LICENSE.dependencies
%license cargo-vendor.txt
%doc README.md docs
%{_bindir}/frame
%{_datadir}/applications/%{app_id}.desktop
%{_metainfodir}/%{app_id}.metainfo.xml
%{_datadir}/icons/hicolor/scalable/apps/%{app_id}.svg
%{_datadir}/icons/hicolor/symbolic/apps/%{app_id}-symbolic.svg

%changelog
* Fri Jan 01 2027 sachesi <xsachesi@pm.me> - 0.5.2-1
- Build against meridian-toolkit, meridian-picture, and meridian crates 0.12.1
- Add openSUSE OBS and Arch AUR packaging

* Wed Dec 30 2026 sachesi <xsachesi@pm.me> - 0.5.1-1
- Build against meridian-toolkit and meridian crates 0.11.2

* Wed Dec 30 2026 sachesi <xsachesi@pm.me> - 0.5.0-1
- Publish File, Edit, View, Go, and Quick Edit Tools menus through the global menu bar and fold them into the window menu when inactive
- Build against meridian-toolkit, meridian-picture, meridian-desktop, meridian-files, meridian-time, and meridian-i18n 0.11.0

* Tue Dec 29 2026 sachesi <xsachesi@pm.me> - 0.4.1-1
- Scroll the Quick Edit tool strip in narrow windows, disable export actions while busy, and preserve annotations during overwrite saves
- Bound EXIF metadata reads, SVG zoom rasterization, HEIF extent parsing, and image encoding arithmetic
- Upload animated frames lazily, skip building closed details panels, and composite JPEG exports directly
- Build against meridian-toolkit, meridian-picture, meridian-desktop, meridian-files, meridian-time, and meridian-i18n 0.10.0

* Sat Dec 26 2026 sachesi <xsachesi@pm.me> - 0.4.0-1
- Add Quick Edit mode with crop, annotation brushes, undo and redo, clipboard export, and save dialogs
- Reject non-regular and oversized files during rotation
- Build against meridian-toolkit, meridian-picture, meridian-desktop, meridian-files, meridian-time, and meridian-i18n 0.9.0

* Thu Dec 24 2026 sachesi <xsachesi@pm.me> - 0.3.2-1
- Build against meridian-toolkit, meridian-picture, meridian-desktop, meridian-files, meridian-time, and meridian-i18n 0.8.3

* Thu Dec 24 2026 sachesi <xsachesi@pm.me> - 0.3.1-1
- Add Russian translations to the desktop entry
- Build against meridian-toolkit, meridian-picture, meridian-desktop, meridian-files, meridian-time, and meridian-i18n 0.8.2

* Thu Dec 24 2026 sachesi <xsachesi@pm.me> - 0.3.0-1
- Switch application ID to org.hexmoss.Frame and show the localized Image Viewer name
- Build against meridian-toolkit, meridian-picture, meridian-desktop, meridian-files, meridian-time, and meridian-i18n 0.8.1

* Tue Dec 22 2026 sachesi <xsachesi@pm.me> - 0.2.0-1
- Add Russian translation catalog and sculpted satin application icon
- Release 0.2.0 against meridian-toolkit 0.7.0 crates

* Fri Dec 18 2026 sachesi <xsachesi@pm.me> - 0.1.2-1
- Follow session clock format in the details panel and read display scale from window geometry
- Build against meridian-toolkit 0.6.1

* Thu Dec 17 2026 sachesi <xsachesi@pm.me> - 0.1.1-1
- Toggle fullscreen on pointer double-click while keeping touch double-tap zoom
- Build against Meridian 0.6.0

* Thu Dec 17 2026 sachesi <xsachesi@pm.me> - 0.1.0-1
- Initial standalone Fedora package for Frame under io.github.meridian_de.frame
- Build with cargo-rpm-macros against Meridian crates and Fluent catalogs
