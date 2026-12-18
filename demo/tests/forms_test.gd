extends "res://tests/test_base.gd"
# Sliders, lists to choose from, and the finer points of text fields.

const PAGE := """<style>
	body { margin: 0; font: 16px sans-serif; color: #fff; }
	body > * { position: absolute; margin: 0; }
	.text { left: 10px; width: 180px; height: 24px; padding: 0; border: 0; background: #000; color: #fff; font: 16px sans-serif; }
	input[type=range] { left: 10px; width: 116px; }
	input[type=range]::after { background: #f0f; }
	select { box-sizing: border-box; left: 210px; width: 100px; height: 30px; }
	select-list { background: #00f; }
	option { height: 20px; padding: 0; }
	</style>
	<input id="range" type="range" style="top:10px">
	<input id="steps" type="range" min="-10" max="10" step="5" value="0" style="top:40px">
	<input id="off" type="range" disabled style="top:70px">
	<select id="list" style="top:10px"><option value="low">Low</option><option value="mid" selected>Middle</option><option disabled>Never</option><option>High</option></select>
	<select id="bottom" style="top:265px"><option>A</option><option>B</option><option>C</option></select>
	<button id="button" style="left:330px; top:10px">Button</button>
	<input id="hint" class="text" placeholder="WWWWWW" style="top:110px">
	<input id="secret" class="text" type="password" style="top:140px">
	<input id="text" class="text" maxlength="20" style="top:170px">
	<textarea id="note" class="text" placeholder="MMM MMM MMM MMM MMM MMM" style="top:200px; width:100px; height:60px"></textarea>"""

var cmd := KEY_MASK_META if OS.get_name() == "macOS" else KEY_MASK_CTRL
var values: Array = []

func _run() -> bool:
	panel.dom_event.connect(func(type: StringName, el: HtmlElement, detail: Dictionary) -> void:
		events.append([type, el.id])
		if type == &"input":
			values.append([el.id, detail.value]))
	panel.load_html(PAGE)
	await _frames(5)
	await _test_range()
	await _test_select()
	await _test_select_with_keys()
	await _test_placeholder()
	await _test_password()
	await _test_undo()
	await _test_surprises()
	panel.load_html(PAGE)
	await _frames(5)
	await _wait(0.3)
	await _frames(5)
	_check("costs nothing", _is_idle())
	panel.load_html("<body style='margin:0'><div id=box></div><input id=plain>")
	await _frames(5)
	panel.query("#box").append_html("<select id=late><option>Late</option></select>")
	await _frames(3)
	var late: Variant = panel.query("#late select-value")
	_check("a list that was not there at first", late != null and late.text == "Late")
	panel.load_html("<body style='margin:0;color:#fff'><input id=plain style='background:#000;color:#fff;border:0'>")
	await _frames(5)
	panel.query("#plain").set_attr("placeholder", "WWWW")
	await _frames(3)
	_check("a placeholder that was not there at first", await _ink_of("plain") > 50)
	return true

func _value(id: String) -> String:
	return panel.query("#" + id).value

func _drag(from: Vector2, to: Vector2) -> void:
	await _move(from)
	await _button(from, MOUSE_BUTTON_LEFT, true)
	var e := InputEventMouseMotion.new()
	e.position = to
	e.global_position = to
	e.button_mask = MOUSE_BUTTON_MASK_LEFT
	await _push(e)
	await _button(to, MOUSE_BUTTON_LEFT, false)

func _test_range() -> void:
	var rect: Rect2 = panel.query("#range").get_rect()
	var y := rect.get_center().y
	_check("range: starts in the middle", _value("range") == "50", _value("range"))
	_pixel(await _shot(), "range: the knob is there", Vector2i(68, int(y)), Color.MAGENTA)
	_check("range: value from the page", _value("steps") == "0", _value("steps"))
	await _move(Vector2(43, y))
	await _click(Vector2(43, y)) # the knob is 16 wide, so its middle goes from 18 to 118
	_check("range: click", _value("range") == "25", _value("range"))
	_check("range: is reported", values == [["range", "25"]], str(values))
	_pixel(await _shot(), "range: the knob moves", Vector2i(43, int(y)), Color.MAGENTA)
	await _drag(Vector2(43, y), Vector2(93, y + 100))
	_check("range: drag", _value("range") == "75", _value("range"))
	await _drag(Vector2(93, y), Vector2(390, y))
	_check("range: not beyond its end", _value("range") == "100", _value("range"))
	await _move(Vector2(30, y))
	_check("range: let go", _value("range") == "100", _value("range"))
	var steps_y: float = panel.query("#steps").get_rect().get_center().y
	await _click(Vector2(102, steps_y))
	_check("range: steps", _value("steps") == "5", _value("steps"))
	await _click(Vector2(60, panel.query("#off").get_rect().get_center().y))
	_check("range: disabled", _value("off") == "50", _value("off"))
	panel.query("#range").value = "0"
	await _frames(3)
	_pixel(await _shot(), "range: set by a script", Vector2i(18, int(y)), Color.MAGENTA)
	panel.query("#range").set_attr("value", "100")
	await _frames(3)
	_pixel(await _shot(), "range: set as an attribute", Vector2i(118, int(y)), Color.MAGENTA)
	panel.query("#range").set_attr("style", "top: 10px")
	await _frames(3)
	_pixel(await _shot(), "range: other styles do not matter", Vector2i(118, int(y)), Color.MAGENTA)
	panel.query("#steps").focus()
	values.clear()
	await _pad(JOY_BUTTON_DPAD_LEFT)
	_check("range: gamepad", _value("steps") == "0" and values == [["steps", "0"]], str(values))
	await _key(KEY_RIGHT)
	await _key(KEY_RIGHT)
	_check("range: arrow keys", _value("steps") == "10" and panel.get_focused_element().id == "steps", _value("steps"))
	await _key(KEY_UP)
	_check("range: up and down move on", panel.get_focused_element().id == "range")
	await _key(KEY_LEFT)
	_check("range: keys take big steps", _value("range") == "95", _value("range"))
	await _touch(Vector2(93, y), true)
	await _touch(Vector2(93, y), false)
	_check("range: touch", _value("range") == "75", _value("range"))

func _is_open(id: String) -> bool:
	return panel.query("#%s select-list" % id).get_rect().size.y > 0.0

func _option(id: String, i: int) -> Vector2:
	return panel.query_all("#%s option" % id)[i].get_rect().get_center()

func _test_select() -> void:
	var at := Vector2(250, 25)
	_check("select: value", _value("list") == "mid", _value("list"))
	_check("select: value without an attribute", _value("bottom") == "A", _value("bottom"))
	_check("select: shows what is chosen", panel.query("#list select-value").text == "Middle")
	_check("select: is closed", not _is_open("list"))
	await _move(at)
	await _click(at)
	_check("select: opens", _is_open("list"))
	var rect: Rect2 = panel.query("#list select-list").get_rect()
	_check("select: below it", rect.position == Vector2(210, 40) and rect.size.x >= 100.0, str(rect))
	_pixel(await _shot(), "select: is drawn", Vector2i(rect.end) - Vector2i(5, 5), Color.BLUE)
	values.clear()
	await _move(_option("list", 2))
	await _click(_option("list", 2))
	_check("select: disabled", _is_open("list") and values.is_empty(), str(values))
	await _move(_option("list", 3))
	await _click(_option("list", 3))
	_check("select: choose", _value("list") == "High" and panel.query("#list select-value").text == "High", _value("list"))
	_check("select: is reported", values == [["list", "High"]], str(values))
	_check("select: closes", not _is_open("list"))
	await _click(at)
	await _click(at)
	_check("select: click it again", not _is_open("list"))
	await _click(at)
	values.clear()
	await _click(Vector2(350, 20))
	_check("select: click somewhere else", not _is_open("list") and values.is_empty())
	await _click(at)
	await _move(Vector2(390, 290))
	await _click(Vector2(390, 290))
	_check("select: click on nothing", not _is_open("list"))
	await _click(Vector2(250, 280))
	rect = panel.query("#bottom select-list").get_rect()
	_check("select: above it, where there is more room", is_equal_approx(rect.end.y, 265.0) and rect.size.y > 0.0, str(rect))
	await _click(Vector2(250, 280))
	panel.query("#list").value = "low"
	await _frames(3)
	_check("select: set by a script", _value("list") == "low" and panel.query("#list select-value").text == "Low")
	panel.query("#list").value = "nothing"
	_check("select: to something that is not there", _value("list") == "low", _value("list"))
	panel.query("#bottom").append_html("<option selected>D</option>")
	await _frames(3)
	_check("select: more options", _value("bottom") == "D" and panel.query_all("#bottom select-list option").size() == 4, _value("bottom"))
	panel.query("#bottom").set_inner_html("<option>X</option><option>Y</option>")
	await _frames(3)
	_check("select: other options", _value("bottom") == "X" and panel.query("#bottom select-value").text == "X", _value("bottom"))

func _test_select_with_keys() -> void:
	panel.query("#list").focus()
	await _key(KEY_ENTER)
	_check("select: Enter opens it", _is_open("list"))
	_check("select: at what is chosen", panel.get_focused_element().text == "Low")
	await _pad(JOY_BUTTON_DPAD_DOWN)
	await _pad(JOY_BUTTON_DPAD_DOWN)
	_check("select: skips what is disabled", panel.get_focused_element().text == "High", panel.get_focused_element().text)
	await _pad(JOY_BUTTON_DPAD_DOWN)
	_check("select: stays inside", panel.get_focused_element().text == "High")
	values.clear()
	await _pad(JOY_BUTTON_A)
	_check("select: choose with a gamepad", _value("list") == "High" and values == [["list", "High"]] and not _is_open("list"), str(values))
	_check("select: focus goes back", panel.get_focused_element().id == "list")
	await _key(KEY_ENTER)
	await _key(KEY_UP)
	_check("select: Escape is used", await _key(KEY_ESCAPE))
	_check("select: Escape", _value("list") == "High" and not _is_open("list") and panel.get_focused_element().id == "list")
	await _key(KEY_ENTER)
	await _key(KEY_TAB)
	_check("select: Tab closes it", not _is_open("list"))

func _ink_of(id: String) -> int:
	return _ink(await _shot(), Rect2i(panel.query("#" + id).get_rect()))

func _test_placeholder() -> void:
	panel.grab_focus()
	panel.query("#button").focus()
	var empty := await _ink_of("hint")
	_check("placeholder", empty > 100, str(empty))
	_check("placeholder: is not the value", _value("hint") == "")
	_check("placeholder: in two lines", await _ink_of("note") > 100)
	var pale := (await _shot()).get_region(Rect2i(panel.query("#hint").get_rect()))
	var brightest := 0.0
	for x in pale.get_width():
		for y in pale.get_height():
			brightest = maxf(brightest, pale.get_pixel(x, y).r)
	_check("placeholder: is pale", brightest > 0.3 and brightest < 0.8, str(brightest))
	panel.query("#hint").focus()
	await _type("i")
	_check("placeholder: goes away", await _ink_of("hint") < empty / 2.0 and _value("hint") == "i", _value("hint"))
	await _key(KEY_BACKSPACE)
	_check("placeholder: comes back", await _ink_of("hint") > 100)
	panel.query("#hint").set_attr("placeholder", "")
	panel.query("#button").focus()
	await _frames(3)
	_check("placeholder: changed by a script", await _ink_of("hint") == 0)

func _test_password() -> void:
	var looks: Array[PackedByteArray] = []
	for text: String in ["iЖ1 ", "W漢.W"]:
		panel.query("#secret").value = text
		await _frames(3)
		looks.append((await _shot()).get_region(Rect2i(panel.query("#secret").get_rect())).get_data())
	_check("password: cannot be seen", looks[0] == looks[1])
	_check("password: but that there is one", await _ink_of("secret") > 50, str(await _ink_of("secret")))
	_check("password: value", _value("secret") == "W漢.W")
	panel.query("#secret").focus()
	await _key(KEY_A, cmd)
	await _key(KEY_X, cmd) # if this fails, it has changed the real clipboard
	_check("password: cannot be cut", _value("secret") == "W漢.W", _value("secret"))

func _test_undo() -> void:
	var text: HtmlElement = panel.query("#text")
	text.focus()
	_check("undo: nothing to undo", await _key(KEY_Z, cmd) and text.value == "")
	await _type("one")
	await _wait(1.2)
	await _type("two")
	await _key(KEY_Z, cmd)
	_check("undo: what was typed in one go", text.value == "one", text.value)
	await _key(KEY_Z, cmd)
	_check("undo: more", text.value == "", text.value)
	values.clear()
	await _key(KEY_Z, cmd | KEY_MASK_SHIFT)
	_check("redo", text.value == "one" and values == [["text", "one"]], str(values))
	await _type("!")
	_check("the caret is in the right place", text.value == "one!", text.value)
	await _key(KEY_Z, cmd | KEY_MASK_SHIFT)
	_check("typing ends redo", text.value == "one!", text.value)
	await _key(KEY_A, cmd)
	await _key(KEY_BACKSPACE)
	await _key(KEY_Z, cmd)
	_check("undo: deleting", text.value == "one!", text.value)
	text.value = "set"
	await _key(KEY_Z, cmd)
	_check("undo: not beyond what a script has set", text.value == "set", text.value)
	panel.query("#hint").focus()
	await _key(KEY_Z, cmd)
	_check("undo: each field for itself", text.value == "set" and _value("hint") == "i", _value("hint"))

const SURPRISES := """<style>body { margin: 0; height: 900px; } body > * { position: absolute; margin: 0; left: 10px; } select { width: 100px; height: 30px; box-sizing: border-box; }</style>
	<div id="box" style="top:100px"><select id="list"><option>A</option><option>B</option></select></div>
	<button id="button" style="top:10px">Button</button>
	<input id="range" type="range" style="top:60px">
	<select id="groups" style="left:200px; top:100px"><optgroup label="Group"><option>C</option></optgroup></select>
	<textarea style="left:200px; top:150px"></textarea>"""

func _surprise() -> void:
	panel.load_html(SURPRISES)
	await _frames(5)
	panel.query("#list").focus()
	await _key(KEY_ENTER)
	_check("is open", _is_open("list"))

# Scripts, and the rest of the page, can do things while a control is in use.
func _test_surprises() -> void:
	for how: String in ["remove", "hide", "empty"]:
		await _surprise()
		match how:
			"remove":
				panel.query("#list").remove()
			"hide":
				panel.query("#box").set_style("display", "none")
			"empty":
				panel.query("#box").set_inner_html("")
		await _frames(3)
		await _key(KEY_DOWN)
		await _key(KEY_UP)
		await _move(Vector2(390, 290))
		if how != "hide": # must also work without
			await _click(Vector2(390, 290))
		panel.query("#button").focus()
		await _key(KEY_DOWN)
		var now: HtmlElement = panel.get_focused_element()
		_check("%s an open list: the rest can be used" % how, now != null and now.id == "range", now.id if now else "nothing")
	await _surprise()
	var before: Rect2 = panel.query("#list select-list").get_rect()
	await _wheel(Vector2(30, 20), MOUSE_BUTTON_WHEEL_DOWN, 1)
	await _wait(0.5)
	var select: Rect2 = panel.query("#list").get_rect()
	var after: Rect2 = panel.query("#list select-list").get_rect()
	_check("the page scrolls", select.position.y < 99.0, str(select))
	_check("an open list moves along", is_equal_approx(after.position.y, select.end.y) and after != before, "%s %s" % [select, after])
	panel.load_html(SURPRISES)
	await _frames(5)
	var y: float = panel.query("#range").get_rect().get_center().y
	await _move(Vector2(40, y))
	await _button(Vector2(40, y), MOUSE_BUTTON_LEFT, true)
	var was := _value("range")
	await _move(Vector2(120, y)) # with no button: where it was let go, nobody knows
	_check("a slider does not stick to the mouse", _value("range") == was, _value("range"))
	await _button(Vector2(120, y), MOUSE_BUTTON_LEFT, false)
	await _move(Vector2(250, 115))
	await _click(Vector2(250, 115))
	var gap: float = panel.query("#groups option").get_rect().position.y - panel.query("#groups optgroup").get_rect().position.y
	_check("groups have a name", gap > 15.0, str(gap))
	panel.query("#range").focus()
	panel.query("#range").set_attr("disabled", "")
	was = _value("range")
	await _key(KEY_LEFT)
	_check("a slider that got disabled", _value("range") == was, _value("range"))
