@tool
@icon("res://addons/simple_html_ui/icon.svg")
class_name HtmlPanel
extends Control
## Shows an HTML page: a menu, a HUD, an inventory.
##
## Set [member source] to a page in your project. Change the page with [method query] or
## [method set_data], and connect to [signal dom_event] to hear about clicks.
## [codeblock]
## @onready var hud: HtmlPanel = $Hud
##
## func _ready() -> void:
##     hud.dom_event.connect(_on_dom_event)
##     hud.set_data({"hp": 75})
##
## func _on_dom_event(type: StringName, element: HtmlElement, _detail: Dictionary) -> void:
##     if type == &"click" and element.closest("#open"):
##         hud.query("#inventory").toggle_class("visible")
## [/codeblock]

## Something happened to an element, like [code]&"click"[/code]. [param detail] has a
## [code]position[/code] and a [code]button[/code] for mouse events, the new [code]value[/code] for
## [code]&"input"[/code], and for [code]&"keydown"[/code] and [code]&"keyup"[/code] a [code]key[/code]
## like [code]"a"[/code] or [code]"Enter"[/code], a [code]keycode[/code] like [constant KEY_A],
## [code]echo[/code], [code]shift[/code], [code]ctrl[/code], [code]alt[/code] and [code]meta[/code].
signal dom_event(type: StringName, element: HtmlElement, detail: Dictionary)
## A page was loaded, also by hot reload. Elements of the page before it are no longer valid.
signal loaded
signal load_failed(message: String)

const _SECONDS_BETWEEN_CHECKS := 0.5
const _WebPanel := preload("res://addons/simple_html_ui/web/web_panel.gd")

## The page to show.
@export_file("*.html") var source := "":
	set(value):
		source = value
		if _native and _native.source != value:
			_native.source = value
		update_configuration_warnings()

## While you run the game from the editor, show changes to the page's files as soon as they are saved.
@export var hot_reload := true

## Clicks on empty parts of the page go to whatever is behind it.
@export var mouse_passthrough := true:
	set(value):
		mouse_passthrough = value
		if _native:
			_native.mouse_passthrough = value

## The page can be used with the keyboard and a gamepad, and text can be typed into it. Call
## [method Control.grab_focus] when a menu opens. Turn it off for a HUD that should leave the arrow
## keys to the game.
@export var focusable := true:
	set(value):
		focusable = value
		focus_mode = FOCUS_ALL if value else FOCUS_NONE

# A script cannot name the native classes: where there is no native code, it would not load.
var _native: Control
var _elements := {} # node key -> WeakRef of HtmlElement, so that the same element is the same object
var _data := {}
var _bindings := {} # name in _data -> Array of [HtmlElement, target]
var _bindings_are_known := false
var _timer: Timer # for hot reload
var _stamps := {} # file -> when it was changed and its size

func _init() -> void:
	mouse_filter = MOUSE_FILTER_IGNORE # the page inside gets the mouse
	focus_mode = FOCUS_ALL
	if OS.has_feature("web"):
		_native = _WebPanel.new()
	elif ClassDB.class_exists(&"HtmlPanelNative"):
		_native = ClassDB.instantiate(&"HtmlPanelNative")
	else:
		push_error("Simple HTML UI does not support this platform: %s" % OS.get_name())
		return
	_native.set_anchors_preset(PRESET_FULL_RECT)
	_native.connect(&"dom_event", _on_dom_event)
	_native.connect(&"loaded", _on_loaded)
	_native.connect(&"load_failed", load_failed.emit)
	add_child(_native, false, INTERNAL_MODE_FRONT)

func _enter_tree() -> void:
	if not _native:
		return
	get_viewport().size_changed.connect(_native.check_scale)
	if Engine.is_editor_hint() or OS.has_feature("editor"):
		_timer = Timer.new()
		_timer.wait_time = _SECONDS_BETWEEN_CHECKS
		_timer.ignore_time_scale = true
		_timer.process_mode = Node.PROCESS_MODE_ALWAYS
		_timer.timeout.connect(_check_files)
		add_child(_timer, false, INTERNAL_MODE_BACK)
		_timer.start() # not autostart: that does nothing in a scene that is being edited

func _exit_tree() -> void:
	if not _native:
		return
	get_viewport().size_changed.disconnect(_native.check_scale)
	if _timer:
		_timer.queue_free()
		_timer = null

func _notification(what: int) -> void:
	if what == NOTIFICATION_FOCUS_ENTER and _native:
		_native.got_focus()
	elif what == NOTIFICATION_FOCUS_EXIT and _native:
		_native.lost_focus()

func _gui_input(event: InputEvent) -> void:
	if _native and _native.key_input(event):
		accept_event()

# Set in _init, and by focusable.
func _validate_property(property: Dictionary) -> void:
	if property.name in [&"mouse_filter", &"focus_mode"]:
		property.usage = PROPERTY_USAGE_NONE

func _get_configuration_warnings() -> PackedStringArray:
	if source.is_empty():
		return ["Set Source to an HTML page."]
	if not FileAccess.file_exists(source):
		return ["There is no file %s." % source]
	return []

## Shows a page from the game's files. Returns false if there is no such file.
func load_file(path: String) -> bool:
	if not _native or not _native.load_file(path):
		return false
	source = path
	return true

## Shows a page from a string. Relative links in it start from [param base_path].
func load_html(html: String, base_path := "res://") -> void:
	if _native:
		_native.load_html(html, base_path)

## Loads the page again.
func reload() -> void:
	if _native:
		_native.reload()

## The first element that matches a CSS selector, or null.
func query(selector: String) -> HtmlElement:
	return _wrap(_native.query(selector)) if _native else null

## All elements that match a CSS selector.
func query_all(selector: String) -> Array[HtmlElement]:
	return _wrap_all(_native.query_all(selector)) if _native else ([] as Array[HtmlElement])

## The element with this id, or null.
func get_element_by_id(id: String) -> HtmlElement:
	return query('[id="%s"]' % id.c_escape())

## The element that the keyboard and gamepad work on, or null.
func get_focused_element() -> HtmlElement:
	return _wrap(_native.get_focused_element()) if _native else null

## Puts values where the page asks for them with [code]data-bind[/code]. Values given before stay,
## and are put in place again when the page is reloaded.
## [codeblock lang=text]
## <b data-bind="hp"></b>
## <div data-bind="style.width: hp_width; class.low: hp_is_low"></div>
## <img data-bind="attr.src: icon">
## [/codeblock]
## [codeblock]
## hud.set_data({"hp": 75, "hp_width": "75%", "hp_is_low": false})
## [/codeblock]
func set_data(values: Dictionary) -> void:
	_data.merge(values, true)
	_show_data(values)

## What the last update of the page took, in milliseconds: style and layout, making a list of
## things to draw, handing it to Godot.
func get_timings() -> Vector3:
	return _native.get_timings() if _native else Vector3.ZERO

func _on_loaded() -> void:
	_elements.clear()
	_contents_changed()
	_check_files.call_deferred()
	loaded.emit()

func _on_dom_event(type: StringName, element: RefCounted, detail: Dictionary) -> void:
	dom_event.emit(type, _wrap(element), detail)

func _wrap(native: RefCounted) -> HtmlElement:
	if not native:
		return null
	@warning_ignore("unsafe_method_access")
	var key: int = native.get_key()
	var known: WeakRef = _elements.get(key)
	var element: HtmlElement = known.get_ref() if known else null
	if not element:
		element = HtmlElement.new(self, native)
		_elements[key] = weakref(element)
	return element

func _wrap_all(natives: Array) -> Array[HtmlElement]:
	var out: Array[HtmlElement] = []
	out.assign(natives.map(_wrap))
	return out

# There are new elements, which may want data.
func _contents_changed() -> void:
	_bindings_are_known = false
	_bindings.clear()
	if not _data.is_empty():
		_show_data(_data)

func _show_data(values: Dictionary) -> void:
	if not _bindings_are_known:
		_bindings_are_known = true
		for element in query_all("[data-bind]"):
			_find_bindings(element)
	for key: String in values:
		for binding: Array in _bindings.get(key, []):
			_show_value(binding[0], binding[1], values[key])

func _find_bindings(element: HtmlElement) -> void:
	var text := element.get_attr("data-bind")
	for part in text.split(";", false):
		var colon := part.find(":")
		var target := part.left(colon).strip_edges() if colon >= 0 else "text"
		if target != "text" and target.get_slice(".", 0) not in ["style", "class", "attr"]:
			push_warning('HtmlPanel: in data-bind="%s": "%s" is not text, style.*, class.* or attr.*' % [text, target])
			continue
		var key := part.substr(colon + 1).strip_edges()
		if not _bindings.has(key):
			_bindings[key] = []
		_bindings[key].append([element, target])

func _show_value(element: HtmlElement, target: String, value: Variant) -> void:
	var name := target.get_slice(".", 1)
	match target.get_slice(".", 0):
		"text":
			element.text = str(value)
		"class":
			if value:
				element.add_class(name)
			else:
				element.remove_class(name)
		"style":
			if value == null:
				element.remove_style(name)
			else:
				element.set_style(name, str(value))
		"attr":
			if value == null or (value is bool and not value):
				element.remove_attr(name)
			else:
				element.set_attr(name, "" if value is bool else str(value))

func _check_files() -> void:
	_native.check_scale()
	if not hot_reload:
		return
	var page_changed := false
	for path: String in _native.get_files():
		if not FileAccess.file_exists(path):
			continue
		var stamp := [FileAccess.get_modified_time(path), FileAccess.get_size(path)]
		var known: Variant = _stamps.get(path)
		_stamps[path] = stamp
		if known != null and known != stamp and not _native.reload_css(path):
			page_changed = true
	if page_changed:
		reload()
