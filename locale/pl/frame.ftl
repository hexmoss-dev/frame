# Polish translation for Frame.

translator-credits = sachesi
about-summary = Przeglądaj obrazy

app-title = Przeglądarka obrazów
window-title = { $name } — Przeglądarka obrazów
picture-accessible-name = Obraz
picture-position = { $current } z { $total }

dialog-open-picture = Otwórz obraz
dialog-save-copy = Zapisz kopię
filter-pictures = Obrazy
filter-png = Obraz PNG
filter-jpeg = Obraz JPEG

menu-open = Otwórz…
menu-open-with = Otwórz za pomocą
menu-file = Plik
menu-edit = Edycja
menu-view = Widok
menu-go = Przejdź
menu-tools = Narzędzia
menu-details = Szczegóły
menu-quick-edit = Szybka edycja
menu-color = Kolor
menu-size = Rozmiar

action-previous-picture = Poprzedni obraz
action-next-picture = Następny obraz
action-fullscreen = Pełny ekran
action-leave-fullscreen = Opuść pełny ekran
action-edit = Edytuj
action-cancel = Anuluj
action-done = Gotowe
action-copy = Kopiuj
action-save = Zapisz
action-save-copy = Zapisz kopię
action-rotate-left = Obróć w lewo
action-rotate-right = Obróć w prawo
action-flip-horizontally = Odbij w poziomie
action-flip-vertically = Odbij w pionie
action-set-wallpaper = Ustaw jako tapetę
action-move-to-trash = Przenieś do kosza
action-undo = Cofnij
action-redo = Ponów

edit-tool-crop = Przytnij
edit-tool-pen = Pióro
edit-tool-highlighter = Zakreślacz
edit-tool-arrow = Strzałka
edit-tool-box = Ramka
edit-tool-text = Tekst
edit-tool-redact = Zamaż
edit-tool-step = Numerowany krok
edit-color-red = Czerwony
edit-color-yellow = Żółty
edit-color-green = Zielony
edit-color-blue = Niebieski
edit-color-black = Czarny
edit-size-small = Cienki
edit-size-medium = Średni
edit-size-large = Gruby
edit-text-placeholder = Tekst
edit-tooltip-key = { $label } ({ $key })
edit-tooltip-undo = Cofnij (Ctrl+Z)
edit-tooltip-redo = Ponów (Ctrl+Shift+Z)
edit-tooltip-copy = Kopiuj (Ctrl+C)
edit-unsaved-title = Niezapisane zmiany
edit-unsaved-body = Masz niezapisane zmiany w „{ $name }”.
edit-keep-editing = Kontynuuj edycję
edit-discard = Odrzuć

shortcut-open = Otwórz
shortcut-first-picture = Pierwszy obraz
shortcut-last-picture = Ostatni obraz
shortcut-zoom-in = Powiększ
shortcut-zoom-out = Pomniejsz
shortcut-whole-picture = Cały obraz
shortcut-actual-size = Rzeczywisty rozmiar

empty-no-picture-title = Brak otwartego obrazu
empty-no-picture-description = Otwórz obraz, aby obejrzeć go oraz pozostałe obrazy w jego folderze.
empty-unreadable-title = Nie można otworzyć obrazu
empty-unreadable-description = Plik może być uszkodzony lub mieć nieobsługiwany format.
empty-unreadable-not-found = Nie znaleziono tego pliku.
empty-unreadable-permission = Nie masz uprawnień do otwarcia tego pliku.

toast-no-pictures-in-folder = Brak obrazów w „{ $name }”
toast-unsupported-file = „{ $name }” nie jest obsługiwanym obrazem
toast-cannot-choose-picture = Nie można wybrać obrazu: { $error }
toast-picture-copied = Skopiowano obraz
toast-moved-to-trash = Przeniesiono „{ $name }” do kosza
toast-cannot-trash = Nie można przenieść „{ $name }” do kosza
toast-wallpaper-set = Ustawiono jako tapetę
toast-cannot-set-wallpaper = Nie można ustawić „{ $name }” jako tapety
toast-cannot-rotate = Nie można obrócić „{ $name }”
toast-cannot-flip = Nie można odbić „{ $name }”
toast-cannot-restore = Nie można przywrócić obrazu
toast-saved = Zapisano „{ $name }”
toast-saved-copy = Zapisano kopię „{ $name }”
toast-cannot-save = Nie można zapisać „{ $name }”: { $error }
toast-cannot-copy-edited = Nie można skopiować obrazu: { $error }
toast-cannot-load-edit = Nie można przygotować „{ $name }” do edycji

detail-dimensions = Wymiary
detail-dimensions-value =
    { $height ->
        [one] { $width } × { $height } piksel
        [few] { $width } × { $height } piksele
        [many] { $width } × { $height } pikseli
       *[other] { $width } × { $height } pikseli
    }
detail-size = Rozmiar
detail-modified = Zmodyfikowano
detail-taken = Wykonano
detail-camera = Aparat
detail-lens = Obiektyw
detail-exposure = Ekspozycja
detail-folder = Folder

exposure-seconds = { $value }{"\u00A0"}s
exposure-fraction-seconds = 1/{ $value }{"\u00A0"}s
exposure-iso = ISO{"\u00A0"}{ $value }
exposure-focal-length = { $value }{"\u00A0"}mm

size-bytes =
    { $count ->
        [one] { $count } bajt
        [few] { $count } bajty
        [many] { $count } bajtów
       *[other] { $count } bajtów
    }
size-kb = { $value } kB
size-mb = { $value } MB
size-gb = { $value } GB
