# Frame

A picture viewer built on `meridian-toolkit`.

Frame shows one picture at a time and steps through the others in its
folder by their names, numbers counted as numbers. A picture is read at
the size it shows, and read again at its own size only when it is zoomed
into, so a folder of large photos opens and turns quickly; the pictures on
either side of the one shown are read ahead. Moving GIF, WebP and PNG
pictures play. Pictures are decoded by `meridian-picture-loader`, a
process of its own for each picture that can open no file and connect
nowhere: PNG, JPEG, GIF, WebP, TIFF, BMP, ICO, JPEG XL and SVG, and HEIC
and AVIF where the system has libde265 and dav1d, transparent ones
included.

A picture dropped on the window opens among the others in its folder; a
folder dropped on it opens at its first picture.

The wheel, a touchpad pinch or two fingers zoom about where they are; a
drag or a touchpad moves a zoomed picture, and a drag across a whole one
turns to the next. A double click or a double tap goes between the whole
picture and its actual size.

F8, or Show Details in the window menu, shows beside the picture its
size, its file's dates and, from its EXIF data, when it was taken and the
camera, lens and exposure it was taken with. The file is read for them
only while they show.

Delete moves the picture shown to the trash and shows the next one; Undo
on the note that follows puts it back. Ctrl+C copies the picture's file,
to paste where files are taken. Open With in the window menu lists the
other apps that open pictures of its kind, those chosen for it first.
Set as Wallpaper hands the picture to the desktop portal, which shows it
on the desktop.

Rotating or flipping a JPEG, PNG or TIFF picture changes the orientation
its file's EXIF data gives it, which viewers apply as they show it, so no
pixel of it is encoded again. A HEIC or AVIF picture keeps its turn and
mirror among its own properties, which are changed the same way, with
those of its thumbnail and alpha and the EXIF orientation that agreed
with them.

Build with `just build` and install with `sudo just install`, to
`/usr/local` unless `prefix` says otherwise; `just set-default` makes
Frame open every kind of picture it reads. The sources of
`meridian-toolkit` and `meridian-picture` are expected beside this
repository, in `../meridian`. `just run` and `just test` build the
`meridian-picture-loader` there and point Frame at it; started any other
way, Frame runs the loader installed with the desktop, and
`MERIDIAN_PICTURE_LOADER` names another.

Licensed under the GNU General Public License, version 3 or later.
