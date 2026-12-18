extends "res://tests/test_base.gd"
# HtmlWorldPanel. The camera sees the panel at one pixel of the page per pixel of the view.

const PAGE := """<style>
	body { margin: 0; font: 16px sans-serif; }
	#red { position: absolute; left: 20px; top: 20px; width: 100px; height: 50px; background: #f00; }
	#half { position: absolute; left: 20px; top: 100px; width: 100px; height: 50px; background: rgba(255, 255, 255, .5); }
	#hover { position: absolute; left: 200px; top: 20px; width: 100px; height: 50px; background: #008000; }
	#hover:hover { background: #ff0; }
	#field { position: absolute; left: 200px; top: 100px; width: 150px; height: 30px; padding: 0; border: 0; background: #224; color: #fff; }
	</style><div id="red"></div><div id="half"></div><div id="hover"></div><input id="field" type="text">"""

var sign: Variant # HtmlWorldPanel
var camera: Camera3D

func _run() -> bool:
	panel.free()
	view.own_world_3d = true
	camera = Camera3D.new()
	camera.projection = Camera3D.PROJECTION_ORTHOGONAL
	camera.size = 3.0
	camera.position.z = 2.0
	view.add_child(camera)
	sign = _make(events)
	await _frames(5)
	await _test_looks()
	await _test_mouse()
	await _test_aim()
	await _test_in_the_way()
	await _test_keys()
	await _test_angles()
	await _test_settings()
	return true

func _make(heard: Array) -> Variant:
	var script: GDScript = load("res://addons/simple_html_ui/html_world_panel.gd")
	var out: Variant = script.new()
	out.page_size = Vector2i(400, 300)
	out.pixel_size = 0.01
	out.page.load_html(PAGE)
	out.page.dom_event.connect(func(type: StringName, el: HtmlElement, _detail: Dictionary) -> void: heard.append([type, el.id]))
	view.add_child(out)
	return out

func _clicked(at: Vector2) -> bool:
	events.clear()
	await _move(at)
	await _click(at)
	return events.any(func(e: Array) -> bool: return e[0] == &"click")

# Where a point of the page is in the view.
func _on_screen(at: Vector2) -> Vector2:
	return camera.unproject_position(sign.global_transform * Vector3(at.x / 100.0 - 2.0, 1.5 - at.y / 100.0, 0.0))

func _test_looks() -> void:
	var img := await _shot()
	_pixel(img, "the page is shown", Vector2i(70, 45), Color.RED)
	_pixel(img, "nothing but the page is shown", Vector2i(150, 200), Color.BLACK)
	_pixel(img, "its left edge", Vector2i(21, 45), Color.RED)
	_pixel(img, "outside its left edge", Vector2i(18, 45), Color.BLACK)
	var half := img.get_pixel(70, 125).r
	_check("half transparent is not darkened twice", half > 0.47 and half < 0.78, str(half))
	sign.page.query("#red").set_style("background", "#00f")
	await _frames(3)
	_pixel(await _shot(), "changes are shown", Vector2i(70, 45), Color.BLUE)
	sign.page.modulate = Color.TRANSPARENT
	await _frames(3)
	_pixel(await _shot(), "a page that does not change is not drawn again", Vector2i(70, 45), Color.BLUE)
	sign.page.modulate = Color.WHITE
	sign.page.query("#red").set_style("background", "#f00")
	await _frames(3)

func _test_mouse() -> void:
	await _move(Vector2(250, 45))
	_pixel(await _shot(), "hover", Vector2i(250, 45), Color.YELLOW)
	_check("hover is reported", events.has([&"mouseenter", "hover"]), str(events))
	await _move(Vector2(250, 250))
	_pixel(await _shot(), "hover ends", Vector2i(250, 45), Color8(0, 128, 0))
	events.clear()
	_check("click", await _clicked(Vector2(250, 45)) and events.count([&"click", "hover"]) == 1, str(events))
	await _move(Vector2(250, 45))
	var e := InputEventMouseButton.new()
	e.position = Vector2(250, 45)
	e.button_index = MOUSE_BUTTON_LEFT
	e.pressed = true
	_check("the game does not get that click", await _push(e))
	await _button(Vector2(250, 45), MOUSE_BUTTON_LEFT, false)
	await _move(Vector2(150, 250))
	e = e.duplicate()
	e.position = Vector2(150, 250)
	_check("clicks on empty parts go on to the game", not await _push(e))
	await _button(Vector2(150, 250), MOUSE_BUTTON_LEFT, false)
	events.clear()
	await _touch(Vector2(250, 45), true)
	await _touch(Vector2(250, 45), false)
	_check("touch", events.count([&"click", "hover"]) == 1, str(events))
	sign.visible = false
	_check("not while hidden", not await _clicked(Vector2(250, 45)))
	sign.visible = true
	sign.interactive = false
	_check("not if not interactive", not await _clicked(Vector2(250, 45)))
	sign.interactive = true
	_check("but again after that", await _clicked(Vector2(250, 45)))

func _test_aim() -> void:
	await _move(Vector2(250, 250))
	sign.aim(view, Vector2(250, 45))
	await _frames(3)
	_pixel(await _shot(), "aim without a mouse", Vector2i(250, 45), Color.YELLOW)
	sign.aim(view, Vector2(250, 250))
	await _frames(3)
	_pixel(await _shot(), "aim somewhere else", Vector2i(250, 45), Color8(0, 128, 0))
	await _wait(0.1)
	await _frames(5)
	for i in 10:
		sign.aim(view, Vector2(250, 250))
		await _frames(1)
	_check("aiming at the same place costs nothing", not sign.page.get_child(0, true).is_processing())

func _test_in_the_way() -> void:
	var wall := StaticBody3D.new()
	var shape := CollisionShape3D.new()
	shape.shape = BoxShape3D.new()
	wall.add_child(shape)
	wall.position = Vector3(0.5, 1.0, 1.0)
	view.add_child(wall)
	for i in 3:
		await physics_frame
	_check("a wall in the way", not await _clicked(Vector2(250, 45)))
	sign.blocked_by = 0
	_check("blocked by nothing", await _clicked(Vector2(250, 45)))
	sign.blocked_by = 1
	wall.position.z = -1.0
	for i in 3:
		await physics_frame
	_check("a wall behind", await _clicked(Vector2(250, 45)))
	wall.free()
	var heard := []
	var front: Variant = _make(heard)
	front.position.z = 0.5
	await _frames(5)
	_check("only the nearest panel is clicked", not await _clicked(Vector2(250, 45)) and heard.has([&"click", "hover"]), str(heard))
	front.position.z = -0.5
	heard.clear()
	_check("the other way around", await _clicked(Vector2(250, 45)) and not heard.has([&"click", "hover"]), str(heard))
	front.free()
	await _frames(3)
	_check("after the other one is gone", await _clicked(Vector2(250, 45)))

func _test_keys() -> void:
	_check("keys are left to the game", not await _type("w"))
	await _move(Vector2(250, 115))
	await _click(Vector2(250, 115))
	_check("a field can be typed into", await _type("Мир") and sign.page.query("#field").value == "Мир", sign.page.query("#field").value)
	var other := LineEdit.new()
	view.add_child(other)
	other.grab_focus()
	await _type("x")
	_check("a control on the screen comes first", other.text == "x" and sign.page.query("#field").value == "Мир")
	other.free()
	await _clicked(Vector2(250, 115))
	await _clicked(Vector2(150, 250))
	_check("a click into the world ends typing", not await _type("w") and sign.page.query("#field").value == "Мир", sign.page.query("#field").value)

func _test_angles() -> void:
	camera.projection = Camera3D.PROJECTION_PERSPECTIVE
	camera.position = Vector3(1, 1, 4)
	sign.rotation = Vector3(0.3, 0.5, 0.1)
	sign.scale = Vector3.ONE * 0.8
	await _frames(3)
	var at := _on_screen(Vector2(290, 60)) # near a corner of the element
	_check("at an angle", await _clicked(at) and events.has([&"click", "hover"]), str(events))
	_check("just beside it", not await _clicked(_on_screen(Vector2(310, 60))))
	camera.position = Vector3(0, 0, -4)
	camera.rotation.y = PI
	sign.rotation = Vector3.ZERO
	sign.scale = Vector3.ONE
	await _frames(3)
	var img := await _shot()
	_pixel(img, "not seen from behind", Vector2i(_on_screen(Vector2(70, 45))), Color.BLACK)
	_check("not clicked from behind", not await _clicked(_on_screen(Vector2(250, 45))))
	sign.double_sided = true
	await _frames(3)
	_pixel(await _shot(), "unless it has two sides", Vector2i(_on_screen(Vector2(70, 45))), Color.RED)
	_check("which can be clicked", await _clicked(_on_screen(Vector2(250, 45))))
	sign.double_sided = false
	sign.billboard = true
	await _frames(3)
	img = await _shot()
	var left := camera.unproject_position(camera.global_basis * Vector3(-1.3, 1.05, 0.0)) # page point (70, 45)
	_pixel(img, "a billboard faces the camera", Vector2i(left), Color.RED)
	var button := camera.unproject_position(camera.global_basis * Vector3(0.5, 1.05, 0.0))
	_check("a billboard can be clicked", await _clicked(button) and events.has([&"click", "hover"]), str(events))
	sign.billboard = false

func _test_settings() -> void:
	camera.transform = Transform3D(Basis.IDENTITY, Vector3(0, 0, 2))
	camera.projection = Camera3D.PROJECTION_ORTHOGONAL
	sign.max_distance = 1.0
	await _frames(3)
	_check("too far away", not await _clicked(Vector2(250, 45)))
	sign.max_distance = 3.0
	_check("near enough", await _clicked(Vector2(250, 45)))
	sign.resolution_scale = 2.0
	await _frames(5)
	_pixel(await _shot(), "twice as sharp", Vector2i(70, 45), Color.RED)
	_pixel(await _shot(), "but not bigger", Vector2i(125, 45), Color.BLACK)
	_check("clicks with that", await _clicked(Vector2(295, 45)) and not await _clicked(Vector2(305, 45)))
	sign.page_size = Vector2i(200, 100)
	await _frames(5)
	_pixel(await _shot(), "another size", Vector2i(170, 145), Color.RED)
	sign.source = "res://tests/pages/basic.html"
	await _frames(5)
	_check("source", sign.page.query("#box") != null)
