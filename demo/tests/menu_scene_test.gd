extends "res://tests/test_base.gd"
# The demo menu works without a mouse.

func _run() -> bool:
	panel.free()
	view.size = Vector2i(1280, 720)
	var scene: Control = load("res://scenes/menu.tscn").instantiate()
	view.add_child(scene)
	panel = scene.get_node("Menu")
	await _frames(10)
	_check("starts at the first button", panel.get_focused_element().id == "start")
	await _pad(JOY_BUTTON_DPAD_RIGHT)
	_check("to the right", panel.get_focused_element().id == "name", panel.get_focused_element().id)
	await _type("Ann")
	await _pad(JOY_BUTTON_DPAD_DOWN)
	await _pad(JOY_BUTTON_A)
	_check("tick", panel.query("#hard").checked)
	await _pad(JOY_BUTTON_DPAD_DOWN)
	await _pad(JOY_BUTTON_DPAD_LEFT)
	_check("volume", panel.get_focused_element().id == "volume" and panel.query("#volume").value == "65", panel.query("#volume").value)
	await _pad(JOY_BUTTON_DPAD_DOWN)
	for button: JoyButton in [JOY_BUTTON_A, JOY_BUTTON_DPAD_DOWN, JOY_BUTTON_A]:
		await _pad(button)
	_check("graphics", panel.query("#status").text == "graphics: High", panel.query("#status").text)
	for i in 8:
		await _pad(JOY_BUTTON_DPAD_DOWN)
	_check("the last save", panel.get_focused_element().text == "Save 8", panel.get_focused_element().text)
	if OS.get_cmdline_user_args().has("--shot"):
		(await _shot()).save_png(OS.get_environment("SHOT"))
	for button: JoyButton in [JOY_BUTTON_DPAD_LEFT, JOY_BUTTON_DPAD_UP, JOY_BUTTON_A]:
		await _pad(button)
	_check("start", panel.query("#status").text == "Ann, hard mode", panel.query("#status").text)
	return true
