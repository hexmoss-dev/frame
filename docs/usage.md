# Using Frame

## Opening pictures

    frame                       # empty window
    frame photo.jpg             # open a picture and browse its folder
    frame ~/Pictures/Trip       # open the first picture in a folder

You can also open a picture from the window menu or with `Ctrl+O`. Dropping a picture onto the window opens it alongside the other pictures in its folder. Dropping a folder onto the window opens the first picture in that folder.

Pictures in a folder are ordered naturally by name, sorting embedded numbers by value (so `2.jpg` comes before `10.jpg`), and hidden files starting with `.` are skipped. Pictures decode at their displayed size first and reload at full resolution when zoomed in, while adjacent pictures are decoded ahead.

Supported formats are PNG, JPEG, GIF, WebP, TIFF, BMP, ICO, JPEG XL, and SVG, plus HEIC and AVIF (including transparency) when `libde265` and `libdav1d` are installed. Animated GIF, WebP, and PNG files play in place. Decoding runs inside `meridian-picture-loader`, a separate sandboxed helper process per file.

## Zooming, panning, and stepping

- Scroll wheel, `Ctrl` with touchpad scroll, or touchpad/touchscreen pinch zooms around the pointer.
- Dragging pans a zoomed picture. Dragging across a picture that fits the window swipes to the previous or next picture.
- Double-tapping on a touchscreen toggles between fit-to-window and actual size (100%).
- Double-clicking a picture or pressing `F11` toggles fullscreen mode. In fullscreen mode, the toolbar and pointer hide after two seconds of rest and reappear on movement.

## Details sidebar

Press `F8` or choose Show Details from the window menu to open the details sidebar. It shows pixel dimensions, file size, modification date, folder, and EXIF metadata (capture date, camera, lens, and exposure). Metadata is read from disk only while the sidebar is open.

## Editing and file actions

- Quick Edit (`E` or the Edit button) opens a floating markup bar with Crop and seven annotation brushes (Pen, Highlighter, Arrow, Box, Text, Redact, and Numbered Step), five colors, three sizes, and Undo/Redo. Copy (`Ctrl+C`) copies the rasterized PNG to the clipboard, and Save a Copy (`Ctrl+Shift+S`) writes a new file without modifying the original. Explicit Save (`Ctrl+S`) is shown only for writable static PNG and JPEG files; animated images and SVGs rasterize the current frame to PNG through Copy or Save a Copy. Closing or leaving Quick Edit with unsaved changes asks whether to keep editing, discard, or save a copy.
- Rotate Left (`Ctrl+Shift+R`), Rotate Right (`Ctrl+R`), Flip Horizontally, and Flip Vertically update JPEG, PNG, and TIFF files by writing the EXIF orientation tag without re-encoding pixels. For HEIC and AVIF files, Frame updates container transform properties along with the thumbnail, alpha plane, and EXIF orientation.
- Move to Trash (`Delete`) sends the current picture to the trash and advances to the next picture in the folder. Click Undo in the toast notification to restore it.
- Copy (`Ctrl+C`) places the current file URI on the clipboard.
- Open With in the window menu lists other installed applications that handle the picture's MIME type, with user-preferred applications first.
- Set as Wallpaper sends the current picture through the desktop wallpaper portal.

## Keyboard shortcuts

| Action | Shortcut |
| --- | --- |
| Open picture | `Ctrl+O` |
| Quick edit | `E` |
| Copy picture | `Ctrl+C` |
| Rotate right | `Ctrl+R` |
| Rotate left | `Ctrl+Shift+R` |
| Move to trash | `Delete` |
| Next picture | `Right`, `Page Down` |
| Previous picture | `Left`, `Page Up` |
| First picture in folder | `Home` |
| Last picture in folder | `End` |
| Zoom in | `+`, `=`, `Ctrl++`, `Ctrl+=` |
| Zoom out | `-`, `Ctrl+-` |
| Fit whole picture | `0`, `Ctrl+0` |
| Actual size (100%) | `1` |
| Show or hide details | `F8` |
| Fullscreen | `F11` |
| Leave fullscreen | `F11`, `Escape` |

## Configuration and environment

Frame stores no configuration or state files on disk. Set `MERIDIAN_PICTURE_LOADER` to use a custom path for the sandboxed decoder helper, and `RUST_LOG=debug` to enable diagnostic logging on stderr.
