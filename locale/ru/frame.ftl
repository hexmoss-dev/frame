# Russian translation for Frame.

translator-credits = sachesi
about-summary = Просматривайте изображения

app-title = Просмотрщик изображений
window-title = { $name } — Просмотрщик изображений
picture-accessible-name = Изображение
picture-position = { $current } из { $total }

dialog-open-picture = Открыть изображение
dialog-save-copy = Сохранить копию
filter-pictures = Изображения
filter-png = Изображение PNG
filter-jpeg = Изображение JPEG

menu-open = Открыть…
menu-open-with = Открыть с помощью
menu-file = Файл
menu-edit = Правка
menu-view = Вид
menu-go = Переход
menu-tools = Инструменты
menu-details = Подробности
menu-quick-edit = Быстрое редактирование
menu-color = Цвет
menu-size = Размер

action-previous-picture = Предыдущее изображение
action-next-picture = Следующее изображение
action-fullscreen = На весь экран
action-leave-fullscreen = Выйти из полноэкранного режима
action-edit = Редактировать
action-cancel = Отмена
action-done = Готово
action-copy = Копировать
action-save = Сохранить
action-save-copy = Сохранить копию
action-rotate-left = Повернуть влево
action-rotate-right = Повернуть вправо
action-flip-horizontally = Отразить по горизонтали
action-flip-vertically = Отразить по вертикали
action-set-wallpaper = Сделать обоями
action-move-to-trash = Переместить в корзину
action-undo = Отменить
action-redo = Повторить

edit-tool-crop = Обрезать
edit-tool-pen = Перо
edit-tool-highlighter = Маркер
edit-tool-arrow = Стрелка
edit-tool-box = Прямоугольник
edit-tool-text = Текст
edit-tool-redact = Скрыть
edit-tool-step = Нумерованный шаг
edit-color-red = Красный
edit-color-yellow = Жёлтый
edit-color-green = Зелёный
edit-color-blue = Синий
edit-color-black = Чёрный
edit-size-small = Тонкий
edit-size-medium = Средний
edit-size-large = Толстый
edit-text-placeholder = Текст
edit-tooltip-key = { $label } ({ $key })
edit-tooltip-undo = Отменить (Ctrl+Z)
edit-tooltip-redo = Повторить (Ctrl+Shift+Z)
edit-tooltip-copy = Копировать (Ctrl+C)
edit-unsaved-title = Несохранённые изменения
edit-unsaved-body = У вас есть несохранённые изменения для «{ $name }».
edit-keep-editing = Продолжить редактирование
edit-discard = Отбросить

shortcut-open = Открыть
shortcut-first-picture = Первое изображение
shortcut-last-picture = Последнее изображение
shortcut-zoom-in = Увеличить
shortcut-zoom-out = Уменьшить
shortcut-whole-picture = Вписать изображение
shortcut-actual-size = Фактический размер

empty-no-picture-title = Изображение не открыто
empty-no-picture-description = Откройте изображение, чтобы просматривать его и другие в той же папке.
empty-unreadable-title = Не удалось открыть изображение
empty-unreadable-description = Этот файл может быть повреждён или иметь неподдерживаемый формат.
empty-unreadable-not-found = Этот файл не найден.
empty-unreadable-permission = У вас нет прав на открытие этого файла.

toast-no-pictures-in-folder = В папке «{ $name }» нет изображений
toast-unsupported-file = «{ $name }» не является поддерживаемым изображением
toast-cannot-choose-picture = Не удалось выбрать изображение: { $error }
toast-picture-copied = Изображение скопировано
toast-moved-to-trash = «{ $name }» перемещено в корзину
toast-cannot-trash = Не удалось переместить «{ $name }» в корзину
toast-wallpaper-set = Установлено как обои
toast-cannot-set-wallpaper = Не удалось установить «{ $name }» как обои
toast-cannot-rotate = Не удалось повернуть «{ $name }»
toast-cannot-flip = Не удалось отразить «{ $name }»
toast-cannot-restore = Не удалось вернуть изображение из корзины
toast-saved = Сохранено «{ $name }»
toast-saved-copy = Сохранена копия «{ $name }»
toast-cannot-save = Не удалось сохранить «{ $name }»: { $error }
toast-cannot-copy-edited = Не удалось скопировать изображение: { $error }
toast-cannot-load-edit = Не удалось подготовить «{ $name }» к редактированию

detail-dimensions = Размеры
detail-dimensions-value =
    { $height ->
        [one] { $width } × { $height } пиксель
        [few] { $width } × { $height } пикселя
        [many] { $width } × { $height } пикселей
       *[other] { $width } × { $height } пикселей
    }
detail-size = Размер
detail-modified = Изменено
detail-taken = Снято
detail-camera = Камера
detail-lens = Объектив
detail-exposure = Экспозиция
detail-folder = Папка

exposure-seconds = { $value }{"\u00A0"}с
exposure-fraction-seconds = 1/{ $value }{"\u00A0"}с
exposure-iso = ISO{"\u00A0"}{ $value }
exposure-focal-length = { $value }{"\u00A0"}мм

size-bytes =
    { $count ->
        [one] { $count } байт
        [few] { $count } байта
        [many] { $count } байт
       *[other] { $count } байт
    }
size-kb = { $value } кБ
size-mb = { $value } МБ
size-gb = { $value } ГБ
