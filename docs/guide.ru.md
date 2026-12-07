# Как пользоваться

1. Добавьте в сцену узел `HtmlPanel` и укажите в поле Source страницу `.html`. Она сразу видна в редакторе.
2. Меняйте страницу из GDScript:

```gdscript
@onready var hud: HtmlPanel = $Hud

func _ready() -> void:
    hud.dom_event.connect(_on_dom_event)
    hud.set_data({"hp": 75, "hp_width": "75%"})

func _on_dom_event(type: StringName, element: HtmlElement, _detail: Dictionary) -> void:
    if type == &"click" and element.closest("#open"):
        hud.query("#inventory").toggle_class("visible")
```

Все методы описаны в справке редактора: ищите `HtmlPanel`, `HtmlElement` и `HtmlWorldPanel`.

## Привязка данных

Страница сама говорит, куда поставить значение:

```html
<b data-bind="hp"></b>
<div data-bind="style.width: hp_width; class.low: hp_is_low"></div>
<img data-bind="attr.src: icon">
```

`set_data` можно вызывать хоть каждый кадр: если значение не изменилось, ничего не перерисовывается.
После перезагрузки страницы данные подставляются снова.

## Файлы

Ссылки на странице пишутся относительно неё или полным путём, например `res://ui/icon.png`. В собранную игру сами
попадают все `.html` и `.css` и всё, что в них упомянуто, кроме исключённого в настройках экспорта.

## Клавиатура и геймпад

Когда меню открылось, вызовите `menu.grab_focus()`, как у обычных кнопок Godot. Дальше всё работает само:
стрелки и крестовина геймпада переходят к ближайшему элементу, Enter, пробел и кнопка A нажимают его, Tab
идёт по порядку.

- Первым выделяется элемент с атрибутом `autofocus`, а если его нет, первый на странице.
- Выделенный элемент оформляется через `:focus-visible`.
- Выделить можно кнопки, поля, ссылки и любой элемент с `tabindex="0"`.
- Чтобы временно отключить часть страницы, например под открытым окном, добавьте ей атрибут `inert`.
- Из кода: `element.focus()`, `element.blur()`, `element.has_focus()`, `menu.get_focused_element()`.

Клавиши, которые странице не нужны, достаются игре. Для HUD снимите галочку Focusable: тогда он вообще
не трогает клавиатуру.

Галочка Mouse Passthrough решает, что будет с кликом по пустому месту: он уйдёт в игру (HUD) или останется
на странице (меню).

## Поля для текста

```html
<input id="name" type="text" maxlength="16">
<input id="hard" type="checkbox">
```

```gdscript
var player_name := menu.query("#name").value
var is_hard := menu.query("#hard").checked

func _on_dom_event(type: StringName, element: HtmlElement, detail: Dictionary) -> void:
    if type == &"input":
        print(element.id, " = ", detail.value)
    if type == &"keydown" and element.id == "name" and detail.key == "Enter":
        start_game()
```

Escape или клик мимо выходит из поля. Пока игрок печатает, буквы не доходят до `_unhandled_input`, но
`Input.is_action_pressed` их видит. Если игра двигает героя через него, проверяйте, что
`get_focused_element()` вернул `null`.

## Страницы в 3D-мире

Добавьте узел `HtmlWorldPanel`. Его страница лежит в `page` и работает как обычный `HtmlPanel`:

```gdscript
$Terminal.page.set_data({"door": "locked"})
$Terminal.page.dom_event.connect(_on_dom_event)
```

Page Size — размер страницы в пикселях, Pixel Size — размер одного пикселя в мире. Если вблизи текст размыт, увеличьте
Resolution Scale. Billboard всегда поворачивает страницу к камере, например полоску здоровья над головой.

Игрок нажимает на страницу мышью. Если мышь захвачена, как в шутере, он целится серединой экрана. Max Distance — как
близко надо подойти, Blocked By — сквозь что нажать нельзя. Если игра целится по-своему, вызывайте `HtmlWorldPanel.aim()`.

Страница перерисовывается, только когда меняется.

## Правки на лету

Пока игра запущена из редактора, сохранённые файлы подхватываются за полсекунды. При правке CSS
меняется только оформление. При правке HTML, картинок или шрифтов страница загружается заново и
приходит сигнал `loaded`; элементы, полученные раньше, больше не действуют.

## Если что-то не работает

Ошибки видны во вкладке Output, с файлом и строкой:

```
res://ui/hud.css:12: unknown property or value: colr
cannot load res://ui/icon.png: file not found (used by res://ui/hud.html)
```

Что поддерживается, написано в [css.ru.md](css.ru.md).
