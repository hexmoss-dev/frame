# English strings for Frame.

translator-credits = translator-credits
about-summary = Look at pictures

app-title = Image Viewer
window-title = { $name } - Image Viewer
picture-accessible-name = Picture
picture-position = { $current } of { $total }

dialog-open-picture = Open Picture
filter-pictures = Pictures

menu-open = Open…
menu-open-with = Open With

action-previous-picture = Previous Picture
action-next-picture = Next Picture
action-fullscreen = Fullscreen
action-leave-fullscreen = Leave Fullscreen
action-copy = Copy
action-rotate-left = Rotate Left
action-rotate-right = Rotate Right
action-flip-horizontally = Flip Horizontally
action-flip-vertically = Flip Vertically
action-set-wallpaper = Set as Wallpaper
action-move-to-trash = Move to Trash
action-undo = Undo

shortcut-open = Open
shortcut-first-picture = First Picture
shortcut-last-picture = Last Picture
shortcut-zoom-in = Zoom In
shortcut-zoom-out = Zoom Out
shortcut-whole-picture = Whole Picture
shortcut-actual-size = Actual Size

empty-no-picture-title = No Picture Open
empty-no-picture-description = Open a picture to see it and the others in its folder.
empty-unreadable-title = Picture Cannot Be Opened
empty-unreadable-description = This file may be damaged or in an unsupported format.
empty-unreadable-not-found = This file could not be found.
empty-unreadable-permission = You do not have permission to open this file.

toast-no-pictures-in-folder = No pictures in “{ $name }”
toast-unsupported-file = “{ $name }” is not a supported picture
toast-cannot-choose-picture = Cannot choose a picture: { $error }
toast-picture-copied = Picture copied
toast-moved-to-trash = “{ $name }” moved to Trash
toast-cannot-trash = Cannot move “{ $name }” to Trash
toast-wallpaper-set = Set as wallpaper
toast-cannot-set-wallpaper = Cannot set “{ $name }” as the wallpaper
toast-cannot-rotate = Cannot rotate “{ $name }”
toast-cannot-flip = Cannot flip “{ $name }”
toast-cannot-restore = Cannot put the picture back

detail-dimensions = Dimensions
detail-dimensions-value =
    { $height ->
        [one] { $width } × { $height } pixel
       *[other] { $width } × { $height } pixels
    }
detail-size = Size
detail-modified = Modified
detail-taken = Taken
detail-camera = Camera
detail-lens = Lens
detail-exposure = Exposure
detail-folder = Folder

exposure-seconds = { $value }{"\u00A0"}s
exposure-fraction-seconds = 1/{ $value }{"\u00A0"}s
exposure-iso = ISO{"\u00A0"}{ $value }
exposure-focal-length = { $value }{"\u00A0"}mm

size-bytes =
    { $count ->
        [one] { $count } byte
       *[other] { $count } bytes
    }
size-kb = { $value } kB
size-mb = { $value } MB
size-gb = { $value } GB
