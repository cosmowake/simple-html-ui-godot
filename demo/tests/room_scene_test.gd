extends "res://tests/test_base.gd"
# The demo room: the player looks at the lock and types the code with the middle of the screen.

func _run() -> bool:
	panel.free()
	view.size = Vector2i(1280, 720)
	view.own_world_3d = true
	var scene: Node3D = load("res://scenes/room.tscn").instantiate()
	view.add_child(scene)
	await _frames(10)
	var player: Node3D = scene.get_node("Player")
	var camera: Camera3D = scene.get_node("Player/Camera")
	var lock: HtmlWorldPanel = scene.get_node("Lock")
	var door: Node3D = scene.get_node("Door")
	if OS.get_cmdline_user_args().has("--shot"):
		(await _shot()).save_png(OS.get_environment("SHOT"))
	player.global_position = lock.global_position + lock.global_basis.z * 1.2
	for code: String in ["1111", "4510"]:
		for digit in code:
			await _press(camera, lock, "[data-key='%s']" % digit)
		_check("the code is shown", lock.page.query("#code").text == code, lock.page.query("#code").text)
		await _press(camera, lock, "[data-key='ok']")
		await _wait(1.5)
		_check("the door, after " + code, (door.position.y > 1.5 + 1.0) == (code == "4510"), str(door.position))
	if OS.get_cmdline_user_args().has("--shot2"):
		(await _shot()).save_png(OS.get_environment("SHOT"))
	return true

func _press(camera: Camera3D, lock: HtmlWorldPanel, selector: String) -> void:
	var at := lock.page.query(selector).get_rect().get_center() - Vector2(lock.page_size) / 2.0
	var target := lock.global_transform * (Vector3(at.x, -at.y, 0.0) * lock.pixel_size)
	var screen := camera.unproject_position(target)
	await _move(screen)
	await _click(screen)
