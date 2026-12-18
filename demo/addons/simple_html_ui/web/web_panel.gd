extends Control
# Does what HtmlPanelNative does, on the web: there the browser itself shows pages, in a layer over the
# game. simple_html_ui.js is the other half of this.

signal dom_event(type: StringName, element: RefCounted, detail: Dictionary)
signal loaded
signal load_failed(message: String)
@warning_ignore("unused_signal")
signal drawn

const _WebElement := preload("res://addons/simple_html_ui/web/web_element.gd")
const _FOLDER := "res://addons/simple_html_ui/web/"
const _DIRECTIONS := {&"ui_left": "left", &"ui_right": "right", &"ui_up": "up", &"ui_down": "down"}
const _BUTTONS: Array[MouseButton] = [MOUSE_BUTTON_LEFT, MOUSE_BUTTON_MIDDLE, MOUSE_BUTTON_RIGHT]
# Where Godot has another name than browsers.
const _KEYS := {" ": "Space", "ArrowLeft": "Left", "ArrowRight": "Right", "ArrowUp": "Up", "ArrowDown": "Down", "Control": "Ctrl"}

static var _browser: JavaScriptObject
static var _on_read: JavaScriptObject # callbacks stop when nothing refers to them
static var _files: PackedStringArray = []
static var _all: Array[Control] = []
static var _warned := false

var source := "":
	set(value):
		source = value
		_html = []
		if is_inside_tree() and not _opening:
			reload()

var mouse_passthrough := true

var js: JavaScriptObject # the browser's half

var _on_event: JavaScriptObject
var _html := [] # if the page came from a string: the string, and where links in it start from
var _has_page := false
var _opening := false # source only follows
var _elements := {} # key -> WeakRef
var _events: Array[Array] = []
var _state := []
var _grabbing := false

func _init() -> void:
	process_mode = PROCESS_MODE_ALWAYS
	if not _browser:
		JavaScriptBridge.eval(FileAccess.get_file_as_string(_FOLDER + "simple_html_ui.js"), true)
		_browser = JavaScriptBridge.get_interface("simpleHtmlUi")
		if not _browser:
			push_error("Simple HTML UI: cannot run JavaScript")
			return
		_on_read = JavaScriptBridge.create_callback(_read_for_browser)
		_browser.start(_on_read, FileAccess.get_file_as_string(_FOLDER + "forms.css"))
	_on_event = JavaScriptBridge.create_callback(_on_js_event)
	js = _browser.create(_on_event)

func _notification(what: int) -> void:
	if what == NOTIFICATION_PREDELETE and js:
		js.destroy()

func _enter_tree() -> void:
	_all.append(self)

func _exit_tree() -> void:
	_all.erase(self)
	update()

func _ready() -> void:
	update()
	if not _has_page:
		reload()

func _process(_delta: float) -> void:
	update()
	if _all[0] == self:
		_sort()

# Puts the page where the panel is.
func update() -> void:
	if not js:
		return
	var shown := is_inside_tree() and is_visible_in_tree() and _is_on_screen()
	# get_screen_transform() leaves out how the game is stretched to fit the window.
	var t := get_viewport().get_screen_transform() * get_global_transform_with_canvas() if shown else Transform2D()
	var owner_control := get_parent_control()
	var awake := shown and get_parent().can_process() # the player cannot use a page that is paused
	var state := [t, size, _opacity(), shown, awake, not mouse_passthrough, owner_control != null and owner_control.focus_mode != FOCUS_NONE]
	if state == _state:
		return
	_state = state
	js.place(t.x.x, t.x.y, t.y.x, t.y.y, t.origin.x, t.origin.y, size.x, size.y, state[2], state[3], state[4], state[5], state[6])

# A viewport in the 3D world is not.
func _is_on_screen() -> bool:
	var viewport := get_viewport()
	while viewport is SubViewport:
		var container := viewport.get_parent() as SubViewportContainer
		if not container:
			if not _warned:
				_warned = true
				push_warning("HtmlPanel: on the web, a page cannot be shown in a viewport of its own or in the 3D world: %s" % get_parent().get_path())
			return false
		viewport = container.get_viewport()
	return true

func _opacity() -> float:
	var opacity := self_modulate.a
	var node: Node = self
	while node is CanvasItem:
		opacity *= (node as CanvasItem).modulate.a
		node = node.get_parent()
	return opacity

# Panels cover one another in the order of the tree.
static func _sort() -> void:
	var sorted := _all.duplicate()
	sorted.sort_custom(func(a: Control, b: Control) -> bool:
		var layers := [a, b].map(func(c: Control) -> int: return c.get_canvas_layer_node().layer if c.get_canvas_layer_node() else 0)
		return layers[0] < layers[1] if layers[0] != layers[1] else b.is_greater_than(a))
	for i in sorted.size():
		if sorted[i].get_meta(&"order", -1) != i:
			sorted[i].set_meta(&"order", i)
			sorted[i].js.order(i)

func _has_point(point: Vector2) -> bool:
	return Rect2(Vector2.ZERO, size).has_point(point) and js != null and js.hit(point.x, point.y)

# Files

static func _read(path: String) -> PackedByteArray:
	if FileAccess.file_exists(path):
		return FileAccess.get_file_as_bytes(path)
	# Images and fonts that no page names are there only as Godot's resources.
	if not ResourceLoader.exists(path):
		return []
	var resource := load(path)
	if resource is FontFile:
		return (resource as FontFile).data
	if resource is Texture2D:
		var image := (resource as Texture2D).get_image()
		if image.is_compressed():
			image.decompress()
		return image.save_png_to_buffer()
	return []

static func _read_for_browser(args: Array) -> void:
	var path := str(args[0])
	var is_file := path.begins_with("res://") or path.begins_with("user://")
	var bytes := _read(path) if is_file else PackedByteArray()
	if bytes.is_empty():
		var why := "file not found" if is_file else "only res:// and user:// files can be loaded"
		push_error("HtmlPanel: cannot load %s: %s (used by %s)" % [path.left(120), why, args[1]])
	elif not _files.has(path):
		_files.append(path)
	_browser.answer = Marshalls.raw_to_base64(bytes) if bytes else ""

func get_files() -> PackedStringArray:
	return _files

func load_file(path: String) -> bool:
	if not FileAccess.file_exists(path):
		var message := "cannot load %s: file not found" % path
		push_error("HtmlPanel: " + message)
		load_failed.emit(message)
		return false
	_opening = true
	source = path
	_opening = false
	_open(FileAccess.get_file_as_string(path), path)
	return true

func load_html(html: String, base: String) -> void:
	_html = [html, base]
	_open(html, base)

func reload() -> bool:
	if _html:
		_open(_html[0], _html[1])
		return true
	if source.is_empty():
		_has_page = false
		if js:
			js.clear()
		return true
	return load_file(source)

func reload_css(_path: String) -> bool:
	return false

func check_scale() -> void:
	pass

func get_timings() -> Vector3:
	return Vector3.ZERO

func _open(html: String, base: String) -> void:
	if not js:
		return
	update()
	_has_page = true
	_elements.clear()
	_events.clear()
	js.load(html, base)
	loaded.emit()

# Elements

func query(selector: String) -> RefCounted:
	return found(js.find_one(0, selector), selector) if js else null

func query_all(selector: String) -> Array:
	return found_all(js.find_all(0, selector), selector) if js else []

func found(key: int, selector: String) -> RefCounted:
	if key < 0:
		push_error("HtmlPanel: bad selector: " + selector)
	return _element(key) if key > 0 else null

func found_all(keys: String, selector: String) -> Array:
	if keys == "bad":
		push_error("HtmlPanel: bad selector: " + selector)
		return []
	return Array(keys.split(" ", false)).map(func(key: String) -> RefCounted: return _element(key.to_int()))

func _element(key: int) -> RefCounted:
	var known: WeakRef = _elements.get(key)
	var element: RefCounted = known.get_ref() if known else null
	if not element:
		element = _WebElement.new(self, key)
		_elements[key] = weakref(element)
	return element

# Events. The browser has them at any time, but games expect them during a frame.

func _on_js_event(args: Array) -> void:
	if _events.is_empty():
		_tell.call_deferred()
	_events.append(args)

func _tell() -> void:
	var events := _events
	_events = []
	for args: Array in events:
		var type := StringName(str(args[0]))
		var key: int = args[1]
		if not js.is_there(key):
			continue
		var detail := {}
		match type:
			&"focus":
				if js.focused() == key and not grab(true):
					js.lose()
			&"input":
				detail = {"value": str(args[2])}
			&"keydown":
				detail = _key_detail(args)
			&"blur":
				pass
			_:
				if type == &"pointerdown":
					grab(true)
				var button: int = args[4]
				detail = {"position": Vector2(args[2], args[3]).snappedf(0.001), "button": _BUTTONS[button] if button >= 0 and button < 3 else MOUSE_BUTTON_LEFT}
		dom_event.emit(type, _element(key), detail)

func _key_detail(args: Array) -> Dictionary:
	var key := str(args[2])
	var keycode := OS.find_keycode_from_string(_KEYS.get(key, key))
	return {"key": key, "keycode": keycode, "echo": args[3], "shift": args[4], "ctrl": args[5], "alt": args[6], "meta": args[7]}

# The focus

func _owner() -> Control:
	var control := get_parent_control()
	return control if control and control.focus_mode != FOCUS_NONE else null

# Takes Godot's focus, but leaves it to the caller what to focus in the page.
func grab(hide: bool) -> bool:
	var control := _owner()
	if not control:
		return false
	if not control.has_focus():
		_grabbing = true
		control.grab_focus(hide)
		_grabbing = false
	return true

func got_focus() -> void:
	# With the mouse it is hidden, and up to the mouse.
	if js and not _grabbing and _owner() and _owner().has_focus(true):
		update()
		js.focus_first()

func lost_focus() -> void:
	if js:
		js.lose()

func get_focused_element() -> RefCounted:
	return _element(js.focused()) if js and js.focused() else null

# Something from the keyboard or a gamepad. Returns whether the page has a use for it. Letters that are
# typed into a field do not get here.
func key_input(event: InputEvent) -> bool:
	if not js:
		return false
	var key := event as InputEventKey
	if not key:
		return _action(event)
	_tell() # what came before the key
	var focused: int = js.focused()
	_report_key(key, focused)
	if not key.pressed:
		return false
	if js.focused() != focused:
		return true # a script has moved it
	if key.keycode == KEY_TAB:
		return _tab(key.shift_pressed)
	if js.in_field() and key.is_action(&"ui_cancel", true):
		js.lose()
		return true
	return _action(event)

func _report_key(key: InputEventKey, focused: int) -> void:
	var text := key.as_text_keycode()
	if key.unicode >= 32:
		text = String.chr(key.unicode)
	else:
		text = OS.get_keycode_string(key.keycode)
		for name: String in _KEYS:
			if _KEYS[name] == text:
				text = name
	var element := _element(focused) if focused else query("body")
	if element:
		dom_event.emit(&"keydown" if key.pressed else &"keyup", element, {"key": text, "keycode": key.keycode, "echo": key.echo,
			"shift": key.shift_pressed, "ctrl": key.ctrl_pressed, "alt": key.alt_pressed, "meta": key.meta_pressed})

func _tab(back: bool) -> bool:
	var control := _owner()
	var next := (control.find_prev_valid_focus() if back else control.find_next_valid_focus()) if control else null
	return js.tab(back, next == null or next == control)

func _action(event: InputEvent) -> bool:
	var stick := event is InputEventJoypadMotion
	var pressed := func(action: StringName) -> bool:
		return event.is_action_pressed(action, true) and (not stick or Input.is_action_just_pressed(action))
	for action: StringName in _DIRECTIONS:
		if pressed.call(action):
			return js.go(_DIRECTIONS[action])
	if js.list_is_open() and (pressed.call(&"ui_cancel") or _is_button(event, JOY_BUTTON_B, &"ui_cancel")):
		js.close_list()
		return true
	if not js.focused() or not (pressed.call(&"ui_accept") or _is_button(event, JOY_BUTTON_A, &"ui_accept")):
		return false
	if not event.is_echo():
		js.click_focused()
	return true

# Godot has no gamepad button for ui_accept, unless the project adds one.
func _is_button(event: InputEvent, button: JoyButton, action: StringName) -> bool:
	var pad := event as InputEventJoypadButton
	return pad and pad.pressed and pad.button_index == button \
		and not InputMap.action_get_events(action).any(func(e: InputEvent) -> bool: return e is InputEventJoypadButton)
