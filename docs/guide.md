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

## Привязка данных

Страница сама говорит, куда поставить значение:

```html
<b data-bind="hp"></b>
<div data-bind="style.width: hp_width; class.low: hp_is_low"></div>
<img data-bind="attr.src: icon">
```

`set_data` можно вызывать хоть каждый кадр: если значение не изменилось, ничего не перерисовывается.
После перезагрузки страницы данные подставляются снова.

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

Что поддерживается, написано в [css.md](css.md).
