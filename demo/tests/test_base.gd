extends SceneTree
# What the tests share: a panel in an off-screen viewport, checks, and a fake mouse.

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
	panel = HtmlPanel.new()
	panel.size = Vector2(400, 300)
	view.add_child(panel)
	if not await _run():
		_check("the test ran to its end", false)
	print("%d passed, %d failed" % [passed, failed])
	quit(1 if failed else 0)

func _run() -> bool:
	return false

func _is_idle() -> bool:
	return not panel.get_child(0, true).is_processing()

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

# Returns whether the page used it: otherwise it goes on to the game.
func _push(e: InputEvent) -> bool:
	view.push_input(e, true)
	var used := view.is_input_handled()
	await _frames(2)
	return used

# With mods like KEY_MASK_SHIFT.
func _key(code: Key, mods := 0, unicode := 0) -> bool:
	var used := false
	for down: bool in [true, false]:
		var e := InputEventKey.new()
		e.keycode = code
		e.physical_keycode = code
		e.unicode = unicode if down else 0
		e.shift_pressed = mods & KEY_MASK_SHIFT
		e.ctrl_pressed = mods & KEY_MASK_CTRL
		e.alt_pressed = mods & KEY_MASK_ALT
		e.meta_pressed = mods & KEY_MASK_META
		e.pressed = down
		used = await _push(e) or used
	return used

func _type(text: String) -> bool:
	var used := true
	for c in text:
		used = await _key(KEY_NONE, 0, c.unicode_at(0)) and used
	return used

func _pad(button: JoyButton) -> bool:
	var used := false
	for down: bool in [true, false]:
		var e := InputEventJoypadButton.new()
		e.button_index = button
		e.pressed = down
		used = await _push(e) or used
	return used

# A touch, and the mouse event that Godot makes of it.
func _touch(at: Vector2, down: bool, finger := 0) -> void:
	var e := InputEventScreenTouch.new()
	e.position = at
	e.index = finger
	e.pressed = down
	await _push(e)
	if finger == 0:
		var m := InputEventMouseButton.new()
		m.device = InputEvent.DEVICE_ID_EMULATION
		m.position = at
		m.global_position = at
		m.button_index = MOUSE_BUTTON_LEFT
		m.button_mask = MOUSE_BUTTON_MASK_LEFT if down else (0 as MouseButtonMask)
		m.pressed = down
		await _push(m)

func _swipe(from: Vector2, to: Vector2, finger := 0) -> void:
	await _touch(from, true, finger)
	for i in 5:
		var e := InputEventScreenDrag.new()
		e.position = from.lerp(to, (i + 1) / 5.0)
		e.relative = (to - from) / 5.0
		e.index = finger
		await _push(e)
	await _wait(0.15) # so that it does not keep rolling
	await _touch(to, false, finger)
