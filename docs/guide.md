# Guide

1. Add an `HtmlPanel` to a scene, and choose an `.html` page in its Source property. The editor shows it right away.
2. Change the page from GDScript:

```gdscript
@onready var hud: HtmlPanel = $Hud

func _ready() -> void:
    hud.dom_event.connect(_on_dom_event)
    hud.set_data({"hp": 75, "hp_width": "75%"})

func _on_dom_event(type: StringName, element: HtmlElement, _detail: Dictionary) -> void:
    if type == &"click" and element.closest("#open"):
        hud.query("#inventory").toggle_class("visible")
```

All methods are described in the editor's help: search it for `HtmlPanel`, `HtmlElement` and `HtmlWorldPanel`.

## Data

The page says where a value goes:

```html
<b data-bind="hp"></b>
<div data-bind="style.width: hp_width; class.low: hp_is_low"></div>
<img data-bind="attr.src: icon">
```

You can call `set_data` every frame: values that did not change cost nothing. If the page is loaded again, they are put
in place again.

## Files

Links in a page are relative to it, or full paths like `res://ui/icon.png`. Exported games contain all `.html` and
`.css` files and everything that they name, except for what you exclude in the export settings.

## Keyboard and gamepad

When a menu opens, call `menu.grab_focus()`, as with Godot's own buttons. The rest happens by itself: arrow keys and the
D-pad go to the nearest element, Enter, Space and the A button press it, Tab goes through all of them.

- The first one to be selected is the one with the attribute `autofocus`, or else the first one on the page.
- Style what is selected with `:focus-visible`.
- Buttons, fields, links, and everything with `tabindex="0"` can be selected.
- To turn off a part of the page for a while, like the one behind a dialog, give it the attribute `inert`.
- In code: `element.focus()`, `element.blur()`, `element.has_focus()`, `menu.get_focused_element()`.

Keys that the page has no use for go to the game. Turn off Focusable for a HUD: then it does not touch the keyboard.

Mouse Passthrough decides about clicks on empty space: they go to the game (for a HUD) or stay on the page (for a menu).

## Text fields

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

Escape or a click somewhere else leaves the field. While the player types, letters do not reach `_unhandled_input`, but
`Input.is_action_pressed` does see them. If your game moves the hero with it, check that `get_focused_element()` is `null`.

## Sliders and lists

```html
<input id="volume" type="range" min="0" max="100" value="70">
<select id="graphics">
  <option value="low">Low</option>
  <option value="high" selected>High</option>
</select>
```

Both have a `value`, a string, and send `input` when the player changes it:

```gdscript
if type == &"input" and element.id == "volume":
    set_volume(float(detail.value))
```

With a gamepad, left and right move a slider; A opens a list, and B closes it.

```css
input[type=range]         { width: 200px; color: orange; }  /* the color is that of the filled part */
input[type=range]::before { height: 6px; }                  /* the line */
input[type=range]::after  { border-radius: 2px; }           /* the knob */

select       { background: #222; color: white; }  /* with ::after, the arrow */
select-value { font-weight: bold; }               /* what is chosen */
select-list  { max-height: 200px; }               /* what opens */
option:hover, option:focus { background: orange; }
```

The knob is 16 pixels wide. If yours is not, it also needs `left: calc((100% - 24px) * var(--value))`, with its width.

## Pages in the 3D world

Add an `HtmlWorldPanel`. Its page is in `page`, and works like any `HtmlPanel`:

```gdscript
$Terminal.page.set_data({"door": "locked"})
$Terminal.page.dom_event.connect(_on_dom_event)
```

Page Size is in pixels, and Pixel Size says how big one is in the world. If text looks blurry up close, raise Resolution
Scale. Billboard always turns the page to the camera, for a health bar above a head.

Players click it with the mouse. If the mouse is captured, as in a shooter, they point with the middle of the screen. Max
Distance is how near they have to be, and Blocked By is what they cannot click through. If your game points in some other
way, call `HtmlWorldPanel.aim()`.

The page is drawn again only when it changes.

## On the web

Export as usual. Games for the web have no native plugins: there the browser shows your pages itself, in a layer over the
game. Godot warns that Simple HTML UI has no "wasm32" library, which does not matter.

Your pages and scripts stay the same, but:

- Pages are above everything that Godot draws. They cover one another in the order of canvas layers and the scene tree.
- `HtmlWorldPanel` shows nothing, and neither does a panel in a `SubViewport` without a `SubViewportContainer`.
- Of a panel's color (`modulate`), only the opacity counts.
- Browsers know more CSS than Simple HTML UI does elsewhere. If your game is for other systems too, look at it there.

## Changes as you save

While the game runs from the editor, it notices saved files within half a second. Changes to CSS only change the looks.
Changes to HTML, images and fonts load the page again: you get the signal `loaded`, and the elements that you had are no
longer valid.

## If something does not work

Mistakes are in the Output tab, with the file and the line:

```
res://ui/hud.css:12: unknown property or value: colr
cannot load res://ui/icon.png: file not found (used by res://ui/hud.html)
```

See also [which CSS works](css.md).
