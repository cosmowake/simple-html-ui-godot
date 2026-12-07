extends "res://tests/test_base.gd"
# Keyboard, gamepad, touch and text fields. Exit code 1 if anything fails.

var details: Array = []

func _run() -> bool:
	panel.dom_event.connect(func(type: StringName, el: HtmlElement, detail: Dictionary) -> void:
		events.append([type, el.id])
		details.append([type, el.id, detail]))
	panel.load_file("res://tests/pages/input.html")
	await _frames(5)
	await _test_tab()
	await _test_navigation()
	await _test_accept()
	await _test_godot_focus()
	await _test_typing()
	await _test_editing()
	await _test_leaving_a_field()
	await _test_composing()
	await _test_values()
	await _test_touch()
	await _test_scrolling()
	await _test_mouse()
	return true

func _focused() -> String:
	var el: Variant = panel.get_focused_element()
	return el.id if el else ""

# Ids of what got the click.
func _clicks(at: Vector2) -> String:
	events.clear()
	await _move(at)
	await _click(at)
	return ",".join(events.filter(func(e: Array) -> bool: return e[0] == &"click").map(func(e: Array) -> String: return e[1]))

func _value(id: String) -> String:
	return panel.query("#" + id).value

func _test_tab() -> void:
	_check("nothing is focused at first", _focused() == "")
	panel.grab_focus()
	await _frames(2)
	_check("the panel's focus goes to the first element", _focused() == "a", _focused())
	_check("focus is reported", events.has([&"focus", "a"]), str(events))
	_pixel(await _shot(), ":focus", Vector2i(80, 30), Color.YELLOW)
	_pixel(await _shot(), ":focus-visible", Vector2i(9, 25), Color.MAGENTA)
	var order: Array[String] = []
	for i in 13:
		order.append(_focused())
		await _key(KEY_TAB)
	_check("Tab order", order == (["a", "b", "c", "d", "f", "name", "note", "check", "i1", "i2", "i3", "i4", "i5"] as Array[String]), str(order))
	_check("Tab wraps around", _focused() == "a", _focused())
	_check("blur is reported", events.has([&"blur", "i5"]))
	await _key(KEY_TAB, KEY_MASK_SHIFT)
	_check("Shift+Tab goes back", _focused() == "i5", _focused())
	var rect: Rect2 = panel.query("#i5").get_rect()
	_check("what has focus is scrolled into view", rect.end.y <= 251, str(rect))
	details.clear()
	await _key(KEY_F5, KEY_MASK_SHIFT)
	var down: Array = details.filter(func(d: Array) -> bool: return d[0] == &"keydown")
	_check("keydown is reported", down.size() == 1 and down[0][1] == "i5" and down[0][2].get("key") == "F5" and down[0][2].get("keycode") == KEY_F5
		and down[0][2].get("shift") == true and down[0][2].get("ctrl") == false, str(details))
	_check("keyup is reported", details.any(func(d: Array) -> bool: return d[0] == &"keyup" and d[2].get("key") == "F5"))
	await _key(KEY_A, 0, "ф".unicode_at(0))
	_check("key is what was typed", details[-1][2].get("keycode") == KEY_A and details.any(func(d: Array) -> bool: return d[2].get("key") == "ф"), str(details))
	_check("keys the page has no use for go on to the game", not await _key(KEY_F5))
	_check("the page keeps Tab", await _key(KEY_TAB))

func _test_navigation() -> void:
	panel.query("#a").focus()
	_check("focus() from a script", _focused() == "a" and panel.query("#a").has_focus() and not panel.query("#b").has_focus())
	for step: Array in [[KEY_RIGHT, "b"], [KEY_RIGHT, "c"], [KEY_DOWN, "f"], [KEY_LEFT, "d"], [KEY_UP, "a"], [KEY_UP, "a"], [KEY_LEFT, "a"]]:
		await _key(step[0])
		_check("arrow to " + step[1], _focused() == step[1], _focused())
	_check("an arrow with nowhere to go is left to the game", not await _key(KEY_UP))
	_check("an arrow that moves focus is not", await _key(KEY_DOWN) and _focused() == "d", _focused())
	for step: Array in [[JOY_BUTTON_DPAD_RIGHT, "f"], [JOY_BUTTON_DPAD_UP, "c"], [JOY_BUTTON_DPAD_LEFT, "b"], [JOY_BUTTON_DPAD_LEFT, "a"],
			[JOY_BUTTON_DPAD_DOWN, "d"], [JOY_BUTTON_DPAD_DOWN, "name"], [JOY_BUTTON_DPAD_RIGHT, "note"], [JOY_BUTTON_DPAD_LEFT, "name"], [JOY_BUTTON_DPAD_DOWN, "check"]]:
		await _pad(step[0])
		_check("gamepad to " + step[1], _focused() == step[1], _focused())
	_check("what is scrolled out of sight is not reached from outside", await _pad(JOY_BUTTON_DPAD_DOWN) and _focused() == "i4", _focused())
	panel.query("#i1").focus()
	panel.query("#check").focus()
	var seen: Array[String] = []
	for i in 5:
		await _pad(JOY_BUTTON_DPAD_DOWN)
		seen.append(_focused())
	_check("gamepad through a list that scrolls", seen == (["i1", "i2", "i3", "i4", "i5"] as Array[String]), str(seen))
	Input.action_press("ui_up")
	var stick := InputEventJoypadMotion.new()
	stick.axis = JOY_AXIS_LEFT_Y
	stick.axis_value = -1.0
	view.push_input(stick, true)
	view.push_input(stick, true)
	_check("stick", _focused() in ["i4", "i3"], _focused())
	Input.action_release("ui_up")
	await _frames(3)
	panel.query("#i2").focus()
	view.push_input(stick, true)
	_check("a stick that is held does not run away", _focused() == "i2", _focused())

func _test_accept() -> void:
	panel.query("#b").focus()
	for press: Callable in [_pad.bind(JOY_BUTTON_A), _key.bind(KEY_ENTER), _key.bind(KEY_SPACE)]:
		events.clear()
		_check("accept is used", await press.call())
		_check("accept clicks once", events.count([&"click", "b"]) == 1, str(events))
		_check("focus stays where it was", _focused() == "b" and not events.has([&"blur", "b"]), str(events))
	events.clear()
	var echo := InputEventKey.new()
	echo.keycode = KEY_SPACE
	echo.pressed = true
	echo.echo = true
	await _push(echo)
	_check("holding a key down does not click again", not events.has([&"click", "b"]))
	panel.query("#check").focus()
	await _pad(JOY_BUTTON_A)
	_check("accept ticks a checkbox", panel.query("#check").checked == true)
	_check("the checkbox says so", events.has([&"input", "check"]), str(events))
	_check("the checkbox keeps focus", _focused() == "check")
	panel.query("#check").checked = false
	_check("checked from a script", panel.query("#check").checked == false)
	panel.query("#check").blur()
	_check("blur() from a script", _focused() == "")
	_check("accept with nothing focused is left to the game", not await _key(KEY_SPACE))
	await _move(Vector2(150, 25))
	events.clear()
	await _click(Vector2(150, 25))
	_check("a mouse click does not leave a focus ring", _focused() == "" and events.has([&"click", "b"]), _focused())
	_check("a disabled button cannot be clicked", await _clicks(Vector2(150, 75)) == "", await _clicks(Vector2(150, 75)))
	await _clicks(Vector2(150, 25))
	_check("a mouse click does not focus something else", not events.any(func(e: Array) -> bool: return e[0] == &"focus"), str(events))
	await _key(KEY_RIGHT)
	_check("arrows go on from what was clicked", _focused() == "c", _focused())

func _test_godot_focus() -> void:
	var other := Button.new()
	other.position = Vector2(300, 260)
	other.size = Vector2(80, 30)
	panel.add_child(other)
	panel.query("#d").focus()
	events.clear()
	other.grab_focus()
	_check("another control takes the focus", _focused() == "" and events.has([&"blur", "d"]), str(events))
	panel.grab_focus()
	_check("the focus comes back to the same element", _focused() == "d", _focused())
	panel.query("#i5").focus()
	await _key(KEY_TAB)
	_check("Tab after the last element goes to the next control", other.has_focus())
	await _key(KEY_TAB)
	_check("Tab comes back to the page", _focused() != "", _focused())
	other.grab_focus()
	panel.query("#c").focus()
	_check("focus() takes the focus from another control", _focused() == "c" and not other.has_focus())
	other.free()
	panel.focusable = false
	_check("focusable off drops the focus", _focused() == "")
	await _move(Vector2(150, 25))
	await _click(Vector2(150, 25))
	_check("a page that is not focusable leaves keys alone", not await _key(KEY_RIGHT) and _focused() == "")
	events.clear()
	await _click(Vector2(150, 25))
	_check("but can be clicked", events.has([&"click", "b"]))
	panel.focusable = true

func _test_typing() -> void:
	var before := _ink(await _shot(), Rect2i(14, 112, 100, 24))
	await _move(Vector2(60, 125))
	events.clear()
	await _click(Vector2(60, 125))
	_check("a click on a field focuses it", _focused() == "name", _focused())
	_check("the game does not get what is typed", await _type("Мир 1"))
	_check("typing", _value("name") == "Мир 1", _value("name"))
	_check("text is drawn", _ink(await _shot(), Rect2i(14, 112, 100, 24)) > before + 40)
	_check("a space does not click", not events.has([&"click", ""]) and events.count([&"click", "name"]) == 1, str(events))
	var inputs: Array = details.filter(func(d: Array) -> bool: return d[0] == &"input" and d[1] == "name")
	_check("typing is reported", inputs.size() == 5 and inputs[0][2].value == "М" and inputs[4][2].value == "Мир 1", str(inputs))
	await _type("23456789")
	_check("maxlength", _value("name") == "Мир 1234", _value("name"))
	details.clear()
	_check("the page keeps Enter", await _key(KEY_ENTER))
	_check("Enter in a field is reported", details.any(func(d: Array) -> bool: return d[0] == &"keydown" and d[2].key == "Enter"), str(details))
	_check("but is not text", _value("name") == "Мир 1234")
	_check("keys like F5 go on to the game", not await _key(KEY_F5))
	await _wait(1.0) # scroll bars take a while to go away
	await _frames(5)
	_check("a field with a caret is idle", _is_idle())

func _test_editing() -> void:
	var word := KEY_MASK_ALT if OS.get_name() == "macOS" else KEY_MASK_CTRL
	var action := KEY_MASK_META if OS.get_name() == "macOS" else KEY_MASK_CTRL
	_check("backspace is used", await _key(KEY_BACKSPACE))
	_check("backspace", _value("name") == "Мир 123", _value("name"))
	await _key(KEY_LEFT)
	_check("arrows move the caret, not the focus", _focused() == "name")
	await _type("x")
	_check("left", _value("name") == "Мир 12x3", _value("name"))
	await _key(KEY_LEFT, KEY_MASK_SHIFT)
	await _type("y")
	_check("typing replaces the selection", _value("name") == "Мир 12y3", _value("name"))
	await _key(KEY_LEFT)
	await _key(KEY_DELETE)
	_check("delete", _value("name") == "Мир 123", _value("name"))
	await _key(KEY_LEFT, word)
	await _type("z")
	_check("a word left", _value("name") == "Мир z123", _value("name"))
	await _key(KEY_BACKSPACE, word)
	_check("delete a word", _value("name") == "Мир 123", _value("name"))
	await _key(KEY_A, action)
	await _type("ok")
	_check("select all", _value("name") == "ok", _value("name"))
	panel.query("#note").focus()
	await _type("a")
	await _key(KEY_ENTER)
	await _type("b")
	_check("Enter in a text area", _value("note") == "a\nb", _value("note").c_escape())
	await _key(KEY_UP)
	_check("up in a text area moves the caret", _focused() == "note")
	if OS.get_cmdline_user_args().has("--clipboard"): # not always: it is the real one
		var old := DisplayServer.clipboard_get()
		panel.query("#name").focus()
		await _key(KEY_A, action)
		await _key(KEY_C, action)
		_check("copy", DisplayServer.clipboard_get() == "ok", DisplayServer.clipboard_get())
		await _key(KEY_X, action)
		_check("cut", _value("name") == "" and DisplayServer.clipboard_get() == "ok")
		DisplayServer.clipboard_set("one\ntwo three")
		await _key(KEY_V, action)
		_check("paste: one line, no longer than maxlength", _value("name") == "one two ", _value("name"))
		await _key(KEY_A, action)
		DisplayServer.clipboard_set("ok")
		await _key(KEY_V, action)
		_check("paste over the selection", _value("name") == "ok", _value("name"))
		DisplayServer.clipboard_set(old)

func _test_leaving_a_field() -> void:
	panel.query("#name").focus()
	await _key(KEY_DOWN)
	_check("down leaves a field of one line", _focused() == "check", _focused())
	panel.query("#name").focus()
	_check("the page keeps Escape", await _key(KEY_ESCAPE))
	_check("Escape leaves a field", _focused() == "", _focused())
	_check("the next Escape is for the game", not await _key(KEY_ESCAPE))
	panel.query("#name").focus()
	await _click(Vector2(350, 280))
	_check("a click outside the page leaves a field", _focused() == "", _focused())
	await _move(Vector2(60, 125))
	await _click(Vector2(60, 125))
	panel.query("#name").remove_attr("id")
	panel.query("[maxlength]").set_attr("id", "name")
	_check("changing a field's attributes keeps it focused", _focused() == "name")
	panel.query("#a").focus()

func _test_composing() -> void:
	var native: Variant = panel.get_child(0, true)
	panel.query("#name").value = ""
	panel.query("#name").focus()
	await _frames(2)
	var empty := _ink(await _shot(), Rect2i(20, 112, 100, 24))
	events.clear()
	native.compose("жзик", Vector2i(4, 0))
	_check("text that is being composed is drawn", _ink(await _shot(), Rect2i(20, 112, 100, 24)) > empty + 20)
	_check("but is not in the value yet", _value("name") == "" and not events.has([&"input", "name"]), _value("name"))
	native.compose("", Vector2i.ZERO)
	await _type("完")
	_check("composed text ends up in the value", _value("name") == "完", _value("name"))
	native.compose("ab", Vector2i(2, 0))
	panel.query("#a").focus()
	_check("text that was never finished is dropped", _value("name") == "完", _value("name"))
	native.compose("ab", Vector2i(2, 0))
	_check("composing without a field does nothing", _value("name") == "完")

func _test_values() -> void:
	var name: Variant = panel.query("#name")
	name.value = "Игрок"
	_check("value from a script", name.value == "Игрок", name.value)
	name.focus()
	await _type("!")
	_check("the caret starts at the end", name.value == "Игрок!", name.value)
	name.value = "Игрок"
	_check("the same value again", name.value == "Игрок", name.value)
	name.value = ""
	name.value = ""
	_check("empty", name.value == "", name.value)
	panel.query("#note").value = "x\ny"
	_check("value of a text area", _value("note") == "x\ny", _value("note"))
	panel.load_html("<input id='v' value='was'><textarea id='t'>text</textarea><button id='x' autofocus>x</button>", "res://")
	_check("value that the page gave", _value("v") == "was" and _value("t") == "text", _value("v") + _value("t"))
	await _frames(3)
	panel.release_focus()
	panel.grab_focus()
	_check("autofocus", _focused() == "x", _focused())
	panel.query("#x").remove()
	_check("a removed element loses the focus", _focused() == "", _focused())
	await _key(KEY_TAB)
	_check("Tab still works", _focused() != "", _focused())
	panel.load_html("<form action='x'><input id='v'><button id='x'>x</button></form>", "res://")
	await _frames(3)
	panel.query("#v").focus()
	await _type("a")
	await _key(KEY_ENTER)
	_check("Enter in a form", _focused() == "v" and _value("v") == "a", _focused())
	panel.query("#x").focus()
	events.clear()
	await _key(KEY_ENTER)
	_check("a button in a form", events.has([&"click", "x"]) and _focused() == "x", str(events))
	panel.load_file("res://tests/pages/input.html")
	await _frames(5)

func _test_touch() -> void:
	events.clear()
	await _touch(Vector2(150, 25), true)
	await _touch(Vector2(150, 25), false)
	_check("a tap clicks once", events.count([&"click", "b"]) == 1 and events.count([&"pointerdown", "b"]) == 1, str(events))
	_pixel(await _shot(), "nothing stays focused", Vector2i(180, 30), Color8(0, 128, 0))
	events.clear()
	await _swipe(Vector2(60, 240), Vector2(60, 200))
	_check("a swipe scrolls", panel.query("#i1").get_rect().position.y < 170, str(panel.query("#i1").get_rect()))
	_check("a swipe is not a click", not events.any(func(e: Array) -> bool: return e[0] == &"click"), str(events))
	events.clear()
	await _touch(Vector2(350, 280), true, 0) # on the game
	await _touch(Vector2(150, 25), true, 1)
	await _touch(Vector2(150, 25), false, 1)
	await _touch(Vector2(350, 280), false, 0)
	_check("a second finger can tap", events.count([&"click", "b"]) == 1, str(events))
	await _touch(Vector2(60, 125), true)
	await _touch(Vector2(60, 125), false)
	_check("a tap on a field focuses it", _focused() == "name", _focused())
	await _type("t")
	_check("and it can be typed into", _value("name") == "t", _value("name"))
	panel.query("#name").blur()

func _test_scrolling() -> void:
	panel.load_file("res://tests/pages/input.html")
	await _frames(5)
	_pixel(await _shot(), "no scroll bar yet", Vector2i(126, 195), Color.BLACK)
	await _move(Vector2(60, 210))
	var pan := InputEventPanGesture.new()
	pan.position = Vector2(60, 210)
	pan.delta = Vector2(0, 1)
	await _push(pan)
	var top: float = panel.query("#i1").get_rect().position.y
	_check("two fingers on a touchpad scroll", top < 180 and top > 120, str(top))
	var img := await _shot()
	var cyan := 0
	for y in range(190, 250):
		cyan += int(img.get_pixel(126, y).g > 0.5 and img.get_pixel(126, y).r < 0.2)
	_check("the scroll bar shows up, in the color of the page", cyan > 10, str(cyan))
	await _wait(1.0)
	await _frames(5)
	_check("the scroll bar goes away", _is_idle())

func _test_mouse() -> void:
	var native: Control = panel.get_child(0, true)
	await _move(Vector2(350, 20))
	_check("cursor: pointer", native.mouse_default_cursor_shape == Control.CURSOR_POINTING_HAND)
	await _move(Vector2(60, 125))
	_check("cursor over a field", native.mouse_default_cursor_shape == Control.CURSOR_IBEAM)
	await _move(Vector2(50, 25))
	_check("cursor over a button", native.mouse_default_cursor_shape == Control.CURSOR_ARROW)
	await _move(Vector2(315, 25))
	events.clear()
	var before := await _shot()
	await _button(Vector2(315, 25), MOUSE_BUTTON_LEFT, true)
	for x in range(320, 385, 5):
		var e := InputEventMouseMotion.new()
		e.position = Vector2(x, 25)
		e.global_position = e.position
		e.button_mask = MOUSE_BUTTON_MASK_LEFT
		await _push(e)
	var after := await _shot()
	await _button(Vector2(385, 25), MOUSE_BUTTON_LEFT, false)
	_check("dragging does not select text", before.get_region(Rect2i(310, 10, 80, 30)).get_data() == after.get_region(Rect2i(310, 10, 80, 30)).get_data())
	_check("and still clicks", events.has([&"click", "hand"]), str(events))
	var behind := [0]
	var game := Control.new()
	game.size = Vector2(400, 300)
	game.gui_input.connect(func(e: InputEvent) -> void: behind[0] += int(e is InputEventMouseButton and e.pressed))
	view.add_child(game)
	view.move_child(game, 0)
	await _move(Vector2(350, 280))
	await _click(Vector2(350, 280))
	_check("empty space lets clicks through", behind[0] == 1)
	panel.mouse_passthrough = false
	await _click(Vector2(350, 280))
	_check("mouse_passthrough off", behind[0] == 1)
	panel.mouse_passthrough = true
	await _click(Vector2(350, 280))
	_check("mouse_passthrough on again", behind[0] == 2)
	game.free()
