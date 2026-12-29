# Ukrainian translation for Frame.

translator-credits = sachesi
about-summary = Переглядайте зображення

app-title = Переглядач зображень
window-title = { $name } — Переглядач зображень
picture-accessible-name = Зображення
picture-position = { $current } із { $total }

dialog-open-picture = Відкрити зображення
dialog-save-copy = Зберегти копію
filter-pictures = Зображення
filter-png = Зображення PNG
filter-jpeg = Зображення JPEG

menu-open = Відкрити…
menu-open-with = Відкрити за допомогою
menu-file = Файл
menu-edit = Редагування
menu-view = Перегляд
menu-go = Перехід
menu-tools = Інструменти
menu-details = Подробиці
menu-quick-edit = Швидке редагування
menu-color = Колір
menu-size = Розмір

action-previous-picture = Попереднє зображення
action-next-picture = Наступне зображення
action-fullscreen = Повний екран
action-leave-fullscreen = Вийти з повного екрана
action-edit = Редагувати
action-cancel = Скасувати
action-done = Готово
action-copy = Копіювати
action-save = Зберегти
action-save-copy = Зберегти копію
action-rotate-left = Повернути ліворуч
action-rotate-right = Повернути праворуч
action-flip-horizontally = Віддзеркалити горизонтально
action-flip-vertically = Віддзеркалити вертикально
action-set-wallpaper = Встановити як шпалери
action-move-to-trash = Перемістити до смітника
action-undo = Скасувати
action-redo = Повторити

edit-tool-crop = Обрізати
edit-tool-pen = Перо
edit-tool-highlighter = Маркер
edit-tool-arrow = Стрілка
edit-tool-box = Рамка
edit-tool-text = Текст
edit-tool-redact = Приховати
edit-tool-step = Нумерований крок
edit-color-red = Червоний
edit-color-yellow = Жовтий
edit-color-green = Зелений
edit-color-blue = Синій
edit-color-black = Чорний
edit-size-small = Тонкий
edit-size-medium = Середній
edit-size-large = Товстий
edit-text-placeholder = Текст
edit-tooltip-key = { $label } ({ $key })
edit-tooltip-undo = Скасувати (Ctrl+Z)
edit-tooltip-redo = Повторити (Ctrl+Shift+Z)
edit-tooltip-copy = Копіювати (Ctrl+C)
edit-unsaved-title = Незбережені зміни
edit-unsaved-body = У вас є незбережені зміни для «{ $name }».
edit-keep-editing = Продовжити редагування
edit-discard = Відкинути

shortcut-open = Відкрити
shortcut-first-picture = Перше зображення
shortcut-last-picture = Останнє зображення
shortcut-zoom-in = Збільшити
shortcut-zoom-out = Зменшити
shortcut-whole-picture = Умістити зображення
shortcut-actual-size = Реальний розмір

empty-no-picture-title = Зображення не відкрито
empty-no-picture-description = Відкрийте зображення, щоб переглядати його та інші в тій самій теці.
empty-unreadable-title = Не вдалося відкрити зображення
empty-unreadable-description = Цей файл може бути пошкоджений або мати непідтримуваний формат.
empty-unreadable-not-found = Цей файл не знайдено.
empty-unreadable-permission = У вас немає дозволу на відкриття цього файлу.

toast-no-pictures-in-folder = У теці «{ $name }» немає зображень
toast-unsupported-file = «{ $name }» не є підтримуваним зображенням
toast-cannot-choose-picture = Не вдалося вибрати зображення: { $error }
toast-picture-copied = Зображення скопійовано
toast-moved-to-trash = «{ $name }» переміщено до смітника
toast-cannot-trash = Не вдалося перемістити «{ $name }» до смітника
toast-wallpaper-set = Встановлено як шпалери
toast-cannot-set-wallpaper = Не вдалося встановити «{ $name }» як шпалери
toast-cannot-rotate = Не вдалося повернути «{ $name }»
toast-cannot-flip = Не вдалося віддзеркалити «{ $name }»
toast-cannot-restore = Не вдалося повернути зображення зі смітника
toast-saved = Збережено «{ $name }»
toast-saved-copy = Збережено копію «{ $name }»
toast-cannot-save = Не вдалося зберегти «{ $name }»: { $error }
toast-cannot-copy-edited = Не вдалося скопіювати зображення: { $error }
toast-cannot-load-edit = Не вдалося підготувати «{ $name }» до редагування

detail-dimensions = Розміри
detail-dimensions-value =
    { $height ->
        [one] { $width } × { $height } піксель
        [few] { $width } × { $height } пікселі
        [many] { $width } × { $height } пікселів
       *[other] { $width } × { $height } пікселів
    }
detail-size = Розмір
detail-modified = Змінено
detail-taken = Знято
detail-camera = Камера
detail-lens = Об’єктив
detail-exposure = Експозиція
detail-folder = Тека

exposure-seconds = { $value }{"\u00A0"}с
exposure-fraction-seconds = 1/{ $value }{"\u00A0"}с
exposure-iso = ISO{"\u00A0"}{ $value }
exposure-focal-length = { $value }{"\u00A0"}мм

size-bytes =
    { $count ->
        [one] { $count } байт
        [few] { $count } байти
        [many] { $count } байтів
       *[other] { $count } байтів
    }
size-kb = { $value } кБ
size-mb = { $value } МБ
size-gb = { $value } ГБ
