extends "res://tests/test_base.gd"
# The demo inventory: carrying things around with the mouse and with a gamepad.

func _run() -> bool:
	panel.free()
	view.size = Vector2i(1280, 720)
	var scene: Control = load("res://scenes/inventory.tscn").instantiate()
	view.add_child(scene)
	panel = scene.get_node("Inventory")
	await _frames(10)
	_check("24 slots", panel.query_all(".slot").size() == 24)
	_check("in a grid", _slot(6).get_rect().position == _slot(0).get_rect().position + Vector2(0, 92), str(_slot(6).get_rect()))
	_check("the first slot has a sword", _item(0) == "sword", _item(0))
	_check("icons are loaded", _slot(0).query("img").get_rect().size == Vector2(48, 48), str(_slot(0).query("img").get_rect()))

	await _move(_middle(0))
	await _frames(3)
	_check("what the mouse is on is described", panel.query("#name").text == "Sword", panel.query("#name").text)
	await _button(_middle(0), MOUSE_BUTTON_LEFT, true)
	await _move(_middle(10))
	await _frames(3)
	if OS.get_cmdline_user_args().has("--shot"):
		(await _shot()).save_png(OS.get_environment("SHOT"))
	await _button(_middle(10), MOUSE_BUTTON_LEFT, false)
	await _frames(3)
	_check("drag", _item(0) == "" and _item(10) == "sword", _item(10))
	var other := _item(1)
	await _click(_middle(10))
	await _click(_middle(1))
	_check("two clicks swap", other != "" and _item(10) == other and _item(1) == "sword", _item(10))

	_slot(1).focus()
	await _pad(JOY_BUTTON_A)
	_check("picked up", _slot(1).has_class("held"))
	await _pad(JOY_BUTTON_DPAD_DOWN)
	await _pad(JOY_BUTTON_A)
	_check("gamepad", _item(1) == "" and _item(7) == "sword" and not panel.query(".held"), _item(7))
	await _button(_middle(7), MOUSE_BUTTON_LEFT, true)
	await _move(Vector2(20, 20))
	await _button(Vector2(20, 20), MOUSE_BUTTON_LEFT, false)
	_check("dropped beside the slots, it goes back", _item(7) == "sword")
	await _move(_middle(8))
	_check("and is no longer held", not panel.query(".held"))
	return true

func _slot(i: int) -> HtmlElement:
	return panel.query_all(".slot")[i]

func _item(i: int) -> String:
	var img := _slot(i).query("img")
	return img.get_attr("src").get_file().get_basename() if img else ""

func _middle(i: int) -> Vector2:
	return _slot(i).get_rect().get_center()
