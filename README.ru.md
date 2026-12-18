# Simple HTML UI

Интерфейс игр на Godot 4 с помощью HTML и CSS: меню, HUD, инвентарь, экраны в 3D-мире.

[In English](README.md) · [Руководство](docs/guide.ru.md) · [Какой CSS работает](docs/css.ru.md) ·
[Скачать](https://github.com/cosmowake/simple-html-ui-godot/releases)

| | |
|---|---|
| ![Главное меню](docs/images/menu.png) | ![Инвентарь с перетаскиванием](docs/images/inventory.png) |
| ![HUD](docs/images/hud.png) | ![Кодовый замок в 3D-мире](docs/images/room.png) |

- **Это не браузер.** Страницу раскладывает [Blitz](https://github.com/DioxusLabs/blitz) с движком CSS из Firefox, а
  рисует сам Godot. Библиотека весит от 15 до 30 МБ, смотря какая система.
- **Настоящий CSS.** Flexbox, grid, переменные, переходы, анимации, градиенты, тени, трансформации.
- **GDScript без JavaScript.** Игра меняет страницу и узнаёт о кликах.
- **Пока ничего не меняется, ничего не тратится.** Смена текста на странице из 200 элементов занимает около 1 мс.
- **Мышь, клавиатура, геймпад и касания.** Всем этим можно управлять полями, галочками, ползунками и списками.
- **Правки видны сразу после сохранения**, и в редакторе, и в запущенной игре.
- **В вебе ничего не надо настраивать.** Там страницы показывает сам браузер, поверх игры.

## Как это выглядит в коде

```html
<style>
  .bar  { width: 300px; height: 20px; border-radius: 10px; overflow: hidden; background: #0008; }
  .fill { height: 100%; background: linear-gradient(90deg, #8e2f2a, #d9554a); transition: width .3s; }
</style>
<div class="bar"><div class="fill" data-bind="style.width: hp"></div></div>
<button id="heal">Лечение</button>
```

```gdscript
@onready var hud: HtmlPanel = $Hud

func _ready() -> void:
    hud.set_data({"hp": "75%"})
    hud.dom_event.connect(_on_dom_event)

func _on_dom_event(type: StringName, element: HtmlElement, _detail: Dictionary) -> void:
    if type == &"click" and element.id == "heal":
        hud.set_data({"hp": "100%"})
```

## Установка

1. Скачайте архив со страницы [Releases](https://github.com/cosmowake/simple-html-ui-godot/releases). В исходниках из
   репозитория нет собранных библиотек, поэтому сами по себе они не заработают.
2. Положите `addons/simple_html_ui` в проект и перезапустите редактор. Включать ничего не надо.
3. Добавьте в сцену узел `HtmlPanel` и выберите страницу в поле Source.

Дальше читайте [руководство](docs/guide.ru.md).

| | |
|---|---|
| Godot | 4.6 и новее, все три рендера |
| Windows, Linux | x86_64 |
| macOS | 11 и новее, Apple Silicon и Intel |
| Web | да, с [некоторыми отличиями](docs/guide.ru.md#в-браузере); пока проверено в Chrome |
| Android, iOS | пока нет |

На других системах игра запустится, но страниц не покажет.

## Если не работает

- **macOS пишет, что не может проверить библиотеку.** Так бывает, если скачать архив браузером. Выполните в папке
  проекта `xattr -dr com.apple.quarantine addons/simple_html_ui`.
- **Windows не загружает библиотеку.** Smart App Control блокирует библиотеки без платной подписи, а у этой её нет.
- **Игра для macOS, собранная на Windows или Linux, не запускается.** Godot не умеет подписывать там библиотеки.
  Собирайте на Mac.
- **В собранной игре нет страниц.** Не используйте режим экспорта «Export selected scenes»: Godot выбрасывает все
  нативные плагины.

Что-то другое? [Напишите в Issues](https://github.com/cosmowake/simple-html-ui-godot/issues), лучше вместе со страницей,
которая не работает.

## Примеры

Они лежат в папке `demo` этого репозитория: `hud.tscn`, `menu.tscn`, `inventory.tscn` и `room.tscn` с экраном в 3D-мире.
Сначала [соберите плагин](#своя-сборка) или положите `addons/simple_html_ui` из архива в `demo/addons`.

## Своя сборка

Нужна, только если хотите менять сам плагин. Установите [Rust](https://rustup.rs) и Python 3, запустите
`scripts/build.sh` и откройте `demo` в Godot.

| | |
|---|---|
| `crates/core` | переводит то, что рисует Blitz, в то, что умеет рисовать Godot; о самом Godot не знает |
| `crates/gdext` | нативная часть: страницы, ввод, файлы, экспорт |
| `demo/addons/simple_html_ui` | то, чем пользуются игры, на GDScript; `web` — часть для браузеров |
| `vendor/blitz-dom` | Blitz с [небольшими правками](vendor/README.md) |

Для тестов нужны шаблоны экспорта Godot, а для веба ещё Node и Chrome:

```sh
GODOT=/путь/к/godot scripts/test.sh
GODOT=/путь/к/godot scripts/web_test.sh
```

## Лицензия

Simple HTML UI под [лицензией MIT](LICENSE). Внутри есть чужая работа: если публикуете игру, покажите где-нибудь
`THIRD_PARTY_LICENSES.md` из архива, например рядом с лицензией Godot.
