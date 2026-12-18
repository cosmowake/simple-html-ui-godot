extends Control
# A game for scripts/web_test.mjs, which runs GDScript in it: gd("panel.query('#hp').text").

var behind := Button.new() # something of the game, behind the page
var panel := HtmlPanel.new()
var presses := 0
var keys: Array[String] = [] # those that reach the game
var events: Array[String] = []
var details: Array[Dictionary] = []
var loads := 0
var failures: Array[String] = []

var _callback: JavaScriptObject

func _ready() -> void:
	behind.size = Vector2(800, 600)
	behind.focus_mode = FOCUS_NONE
	behind.pressed.connect(func() -> void: presses += 1)
	add_child(behind)
	panel.size = Vector2(400, 300)
	panel.position = Vector2(100, 50)
	panel.dom_event.connect(func(type: StringName, element: HtmlElement, detail: Dictionary) -> void:
		events.append("%s %s" % [type, element.id if element.id else element.tag])
		details.append(detail))
	panel.loaded.connect(func() -> void: loads += 1)
	panel.load_failed.connect(failures.append)
	add_child(panel)
	_callback = JavaScriptBridge.create_callback(_run)
	JavaScriptBridge.get_interface("window").gd_call = _callback

func _unhandled_key_input(event: InputEvent) -> void:
	keys.append(("" if event.is_pressed() else "-") + (event as InputEventKey).as_text_keycode())

# Callbacks cannot return anything to JavaScript.
func _run(args: Array) -> void:
	var code: String = args[0]
	JavaScriptBridge.get_interface("window").gd_answer = _evaluate(code)

func _evaluate(code: String) -> String:
	var expression := Expression.new()
	if expression.parse(code) != OK:
		return JSON.stringify({"error": expression.get_error_text()})
	var value: Variant = expression.execute([], self)
	if expression.has_execute_failed():
		return JSON.stringify({"error": expression.get_error_text()})
	if value is Rect2:
		value = [value.position.x, value.position.y, value.size.x, value.size.y]
	elif value is Vector2:
		value = [value.x, value.y]
	return JSON.stringify({"value": value})

func forget() -> void:
	events.clear()
	details.clear()
	keys.clear()
	presses = 0

func pad(button: int) -> void:
	for down: bool in [true, false]:
		var event := InputEventJoypadButton.new()
		event.button_index = button as JoyButton
		event.pressed = down
		Input.parse_input_event(event)

func texts(elements: Array) -> Array:
	return elements.map(func(e: HtmlElement) -> String: return e.text)

func same(a: Variant, b: Variant) -> bool:
	return a == b

func is_null(a: Variant) -> bool:
	return a == null

func write(path: String, text: String) -> void:
	FileAccess.open(path, FileAccess.WRITE).store_string(text)

func last_detail(type: String) -> String:
	for i in range(events.size() - 1, -1, -1):
		if events[i].begins_with(type):
			return str(details[i])
	return ""

func add_second() -> void:
	var second := HtmlPanel.new()
	second.name = "Second"
	second.size = panel.size
	second.position = panel.position
	add_child(second)
	second.load_html("<body style='margin:0'><div style='height:50px;background:#00f'></div>")

func remove_second() -> void:
	get_node("Second").queue_free()

func add_viewport(in_container: bool) -> void:
	var viewport := SubViewport.new()
	viewport.size = Vector2i(400, 300)
	var parent: Node = Node.new()
	if in_container:
		parent = SubViewportContainer.new()
		(parent as Control).position = panel.position + Vector2(20, 30)
	parent.name = "Parent"
	add_child(parent)
	parent.add_child(viewport)
	var inner := HtmlPanel.new()
	inner.position = Vector2(10, 10)
	inner.size = Vector2(300, 200)
	viewport.add_child(inner)
	inner.load_html("<body style='margin:0'><div id='in' style='width:100px;height:50px'></div>")

func remove_viewport() -> void:
	get_node("Parent").queue_free()
