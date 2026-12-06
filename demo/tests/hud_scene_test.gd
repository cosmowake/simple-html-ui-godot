extends SceneTree
# The demo scene reacts to clicks.
func _initialize() -> void:
	var view := SubViewport.new()
	view.size = Vector2i(1280, 720)
	root.add_child(view)
	view.notify_mouse_entered()
	var scene: Control = load("res://scenes/hud.tscn").instantiate()
	view.add_child(scene)
	for i in 10:
		await process_frame
	var hud: Variant = scene.get_node("Hud")
	await _click(view, Vector2(430, 678)) # first skill
	await _click(view, Vector2(997, 277)) # first slot, on its icon
	var ok: bool = hud.query("#hp-val").text == "64 / 100" and hud.query(".slot").has_class("sel")
	print("demo scene: ", "ok" if ok else "FAIL %s / %s" % [hud.query("#hp-val").text, hud.query(".slot").get_attr("class")])
	quit(0 if ok else 1)

func _click(view: SubViewport, at: Vector2) -> void:
	for step in 3:
		var e: InputEventMouse = InputEventMouseMotion.new() if step == 0 else InputEventMouseButton.new()
		e.position = at
		e.global_position = at
		if step > 0:
			e.button_index = MOUSE_BUTTON_LEFT
			e.pressed = step == 1
		view.push_input(e, true)
		await process_frame
		await process_frame
