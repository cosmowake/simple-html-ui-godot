# Simple HTML UI

Game UI for Godot 4 in HTML and CSS: menus, HUDs, inventories, screens in the 3D world.

[По-русски](README.ru.md) · [Guide](docs/guide.md) · [Which CSS works](docs/css.md) ·
[Download](https://github.com/cosmowake/simple-html-ui-godot/releases)

| | |
|---|---|
| ![Main menu](docs/images/menu.png) | ![Inventory with drag and drop](docs/images/inventory.png) |
| ![HUD](docs/images/hud.png) | ![A keypad in the 3D world](docs/images/room.png) |

- **Not a browser.** Pages are laid out by [Blitz](https://github.com/DioxusLabs/blitz), which uses Firefox's CSS
  engine, and drawn by Godot itself. The library is 15 to 30 MB, depending on the system.
- **Real CSS.** Flexbox, grid, variables, transitions, animations, gradients, shadows, transforms.
- **GDScript, no JavaScript.** Your game changes the page and hears about clicks.
- **Costs nothing while nothing changes.** Changing a text in a page with 200 elements takes about 1 ms.
- **Mouse, keyboard, gamepad and touch.** Text fields, checkboxes, sliders and lists work with all of them.
- **See changes as you save**, in the editor and in the running game.
- **Nothing to set up on the web.** There the browser shows your pages, over the game.

## How it looks in code

```html
<style>
  .bar  { width: 300px; height: 20px; border-radius: 10px; overflow: hidden; background: #0008; }
  .fill { height: 100%; background: linear-gradient(90deg, #8e2f2a, #d9554a); transition: width .3s; }
</style>
<div class="bar"><div class="fill" data-bind="style.width: hp"></div></div>
<button id="heal">Heal</button>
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

## Installing

1. Download the zip from [Releases](https://github.com/cosmowake/simple-html-ui-godot/releases). The source code of this
   repository has no built libraries, so it does not work as it is.
2. Put `addons/simple_html_ui` into your project and restart the editor. There is nothing to turn on.
3. Add an `HtmlPanel` to a scene, and choose a page in its Source property.

Then read the [guide](docs/guide.md).

| | |
|---|---|
| Godot | 4.6 or newer, all three renderers |
| Windows, Linux | x86_64 |
| macOS | 11 or newer, Apple Silicon and Intel |
| Web | yes, with [some differences](docs/guide.md#on-the-web); tried in Chrome so far |
| Android, iOS | not yet |

On other systems your game starts and shows no pages.

## If it does not work

- **macOS says that it cannot check the library for malware.** This happens if you download the zip with a browser. Run
  `xattr -dr com.apple.quarantine addons/simple_html_ui` in your project.
- **Windows does not load the library.** Smart App Control blocks libraries without a paid signature, and this one has
  none.
- **A macOS game exported on Windows or Linux does not start.** Godot cannot sign libraries there. Export on a Mac.
- **An exported game shows no pages.** Do not use the export mode "Export selected scenes": Godot leaves out all native
  plugins.

Something else? [Open an issue](https://github.com/cosmowake/simple-html-ui-godot/issues), best with the page that does
not work.

## Examples

They are in the folder `demo` of this repository: `hud.tscn`, `menu.tscn`, `inventory.tscn`, and `room.tscn`, which has a
screen in the 3D world. [Build the plugin](#building-it-yourself) first, or put `addons/simple_html_ui` from the zip into
`demo/addons`.

## Building it yourself

You only need this if you want to change the plugin. Install [Rust](https://rustup.rs) and Python 3, run
`scripts/build.sh`, and open `demo` with Godot.

| | |
|---|---|
| `crates/core` | from what Blitz draws to what Godot can draw; knows nothing of Godot |
| `crates/gdext` | the native part: pages, input, files, export |
| `demo/addons/simple_html_ui` | what games use, in GDScript; `web` is the part for browsers |
| `vendor/blitz-dom` | Blitz with [a few changes](vendor/README.md) |

Tests need Godot's export templates, and those for the web also Node and Chrome:

```sh
GODOT=/path/to/godot scripts/test.sh
GODOT=/path/to/godot scripts/web_test.sh
```

## License

Simple HTML UI is under the [MIT license](LICENSE). It contains the work of others: if you publish a game, show
`THIRD_PARTY_LICENSES.md` from the zip somewhere, for example next to the license of Godot.
