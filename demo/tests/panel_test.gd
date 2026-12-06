extends SceneTree
# End-to-end check of HtmlPanel. Exit code 1 if anything fails.

var view: SubViewport
var failed := 0
var passed := 0
var panel: Variant # not HtmlPanel: a missing method must fail the test, not the script
var events: Array = []

func _initialize() -> void:
	# Not the window: the real mouse would interfere, and macOS stops drawing windows that are covered.
	view = SubViewport.new()
	view.size = Vector2i(400, 300)
	view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	root.add_child(view)
	view.notify_mouse_entered()
	RenderingServer.set_default_clear_color(Color.BLACK)
	panel = ClassDB.instantiate("HtmlPanel")
	panel.size = Vector2(400, 300)
	view.add_child(panel)
	for m in ["load_file", "load_html", "query", "query_all"]:
		if not panel.has_method(m):
			_check("HtmlPanel.%s exists" % m, false)
	var finished := false
	if failed == 0:
		finished = await _run()
	if not finished:
		_check("the test ran to its end", false)
	print("%d passed, %d failed" % [passed, failed])
	quit(1 if failed else 0)

func _run() -> bool:
	panel.dom_event.connect(func(type: StringName, el: Variant) -> void: events.append([type, el.id]))
	_check("load_file succeeds", panel.load_file("res://tests/pages/basic.html"))
	await _frames(5)
	var img := await _shot()
	_pixel(img, "box from external css", Vector2i(70, 45), Color.RED)
	_pixel(img, "nothing outside the box", Vector2i(130, 45), Color.BLACK)
	_pixel(img, "gradient start", Vector2i(201, 70), Color.BLACK)
	_pixel(img, "gradient end", Vector2i(298, 70), Color.WHITE)
	_pixel(img, "image", Vector2i(220, 120), Color8(0x20, 0x40, 0xff))
	_check("text is drawn", _ink(img, Rect2i(20, 160, 90, 20)) > 60)
	_check("@font-face text is bolder", _ink(img, Rect2i(20, 190, 90, 20)) > _ink(img, Rect2i(20, 160, 90, 20)) * 1.1,
		"%d vs %d" % [_ink(img, Rect2i(20, 190, 90, 20)), _ink(img, Rect2i(20, 160, 90, 20))])
	_pixel(img, "list content visible", Vector2i(250, 200), Color.AQUA)
	_pixel(img, "list content clipped", Vector2i(250, 230), Color.BLACK)

	await _frames(10)
	_check("idle page does not process", not panel.is_processing())

	var label: Variant = panel.query("#label")
	_check("query finds an element", label != null and label.id == "label")
	_check("query returns null when nothing matches", panel.query("#nope") == null)
	_check("query_all", panel.query_all("#list div").size() == 3)
	_check("text reads", label.text == "Здоровье")
	label.text = ""
	await _frames(3)
	_check("text can be emptied", _ink(await _shot(), Rect2i(20, 160, 90, 20)) == 0)
	label.text = "72"
	await _frames(3)
	_check("text can be set again", label.text == "72" and _ink(await _shot(), Rect2i(20, 160, 90, 20)) > 20)

	var box: Variant = panel.query("#box")
	box.add_class("on")
	_check("has_class", box.has_class("on"))
	await _frames(3)
	_pixel(await _shot(), "class changes style", Vector2i(70, 45), Color.BLUE)
	box.remove_class("on")
	box.set_style("background", "lime")
	await _frames(3)
	_pixel(await _shot(), "set_style", Vector2i(70, 45), Color.LIME)

	await _move(Vector2(70, 120))
	_pixel(await _shot(), "hover style", Vector2i(110, 135), Color.YELLOW)
	await _move(Vector2(350, 280))
	_pixel(await _shot(), "hover ends", Vector2i(110, 135), Color8(0, 128, 0))
	events.clear()
	await _move(Vector2(110, 135))
	await _click(Vector2(110, 135))
	_check("click is reported once", events.count([&"click", "button"]) == 1, str(events))
	var behind := [0]
	var game := Control.new()
	game.size = Vector2(400, 300)
	game.gui_input.connect(func(e: InputEvent) -> void: behind[0] += int(e is InputEventMouseButton and e.pressed))
	view.add_child(game)
	view.move_child(game, 0)
	await _click(Vector2(110, 135))
	_check("elements catch clicks", behind[0] == 0)
	await _click(Vector2(350, 280))
	_check("empty space lets clicks through", behind[0] == 1)
	game.free()

	panel.query("#bar").set_style("width", "100px")
	# On a busy machine a timer can oversleep the whole transition: look at every frame instead.
	var widths: Array[int] = []
	for i in 60:
		widths.append(_run_length(await _shot(), 30))
		if widths[-1] == 100:
			break
	var between := widths.filter(func(w: int) -> bool: return w > 20 and w < 100)
	_check("transition passes through the middle", between.size() >= 2, str(widths))
	var sorted := widths.duplicate()
	sorted.sort()
	_check("transition only grows", widths == sorted, str(widths))
	await _wait(0.8)
	_check("transition ends", _run_length(await _shot(), 30) == 100, str(_run_length(await _shot(), 30)))
	await _frames(10)
	_check("idle again after the transition", not panel.is_processing())

	await _wheel(Vector2(250, 190), MOUSE_BUTTON_WHEEL_DOWN, 3)
	await _wait(0.5)
	_check("wheel scrolls the list", _near((await _shot()).get_pixel(250, 190), Color.AQUA) == false)

	panel.size = Vector2(300, 200)
	await _frames(3)
	_pixel(await _shot(), "survives a resize", Vector2i(70, 45), Color.LIME)
	panel.load_html("<body style='margin:0;background:#f0f'></body>", "res://tests/pages/x.html")
	await _frames(3)
	_pixel(await _shot(), "load_html replaces the page", Vector2i(150, 100), Color.MAGENTA)
	_check("elements of the old page are dead, not crashing", label.text == "")
	_check("missing file is reported", not panel.load_file("res://tests/pages/missing.html"))
	return true

func _check(name: String, ok: bool, info := "") -> void:
	if ok:
		passed += 1
	else:
		failed += 1
		print("FAIL  ", name, "  ", info)

func _near(a: Color, b: Color) -> bool:
	return absf(a.r - b.r) < 0.06 and absf(a.g - b.g) < 0.06 and absf(a.b - b.b) < 0.06

func _pixel(img: Image, name: String, at: Vector2i, want: Color) -> void:
	var got := img.get_pixelv(at)
	_check(name, _near(got, want), "pixel %s is %s, want %s" % [at, got.to_html(false), want.to_html(false)])

func _ink(img: Image, r: Rect2i) -> int:
	var n := 0
	for y in range(r.position.y, r.end.y):
		for x in range(r.position.x, r.end.x):
			n += int(img.get_pixel(x, y).v > 0.3)
	return n

func _run_length(img: Image, y: int) -> int:
	var n := 0
	while _near(img.get_pixel(200 + n, y), Color.MAGENTA):
		n += 1
	return n

func _frames(n: int) -> void:
	for i in n:
		await process_frame

func _wait(seconds: float) -> void:
	await create_timer(seconds).timeout

func _shot() -> Image:
	await process_frame
	RenderingServer.force_draw(false)
	return view.get_texture().get_image()

func _move(to: Vector2) -> void:
	var e := InputEventMouseMotion.new()
	e.position = to
	e.global_position = to
	view.push_input(e, true)
	await _frames(3)

func _click(at: Vector2) -> void:
	for down: bool in [true, false]:
		await _button(at, MOUSE_BUTTON_LEFT, down)

func _wheel(at: Vector2, button: MouseButton, times: int) -> void:
	await _move(at)
	for i in times:
		await _button(at, button, true)
		await _button(at, button, false)

func _button(at: Vector2, button: MouseButton, down: bool) -> void:
	var e := InputEventMouseButton.new()
	e.position = at
	e.global_position = at
	e.button_index = button
	e.button_mask = (MOUSE_BUTTON_MASK_LEFT if down and button == MOUSE_BUTTON_LEFT else 0) as MouseButtonMask
	e.pressed = down
	view.push_input(e, true)
	await _frames(2)
