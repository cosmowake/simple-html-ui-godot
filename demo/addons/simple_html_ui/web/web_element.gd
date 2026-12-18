extends RefCounted
# Does what HtmlElementNative does, on the web.

var _panel: Object # web_panel.gd
var _key: int

func _init(panel: Object, key: int) -> void:
	_panel = panel
	_key = key

# The browser's half of the panel.
var _js: Variant:
	get: return _panel.js if is_instance_valid(_panel) else null

func get_key() -> int:
	return _key

func is_valid() -> bool:
	return _js != null and _js.is_there(_key)

func get_id() -> String:
	return get_attr("id")

func get_tag() -> String:
	return _js.tag_of(_key) if _js else ""

func get_text() -> String:
	return _js.text_of(_key) if _js else ""

func set_text(text: String) -> void:
	if _js:
		_js.set_text_of(_key, text)

func get_value() -> String:
	return _js.value_of(_key) if _js else ""

func set_value(value: String) -> void:
	if _js:
		_js.set_value_of(_key, value)

func get_checked() -> bool:
	return _js != null and _js.is_checked(_key)

func set_checked(on: bool) -> void:
	if _js:
		_js.set_checked_of(_key, on)

func has_attr(name: String) -> bool:
	return _js != null and _js.has_attribute_of(_key, name)

func get_attr(name: String) -> String:
	return _js.attribute_of(_key, name) if _js else ""

func set_attr(name: String, value: String) -> void:
	if _js:
		_js.set_attribute_of(_key, name, value)

func remove_attr(name: String) -> void:
	if _js:
		_js.remove_attribute_of(_key, name)

func has_class(name: String) -> bool:
	return _js != null and _js.has_class_of(_key, name)

func add_class(name: String) -> void:
	if _js:
		_js.set_class_of(_key, name, true)

func remove_class(name: String) -> void:
	if _js:
		_js.set_class_of(_key, name, false)

func toggle_class(name: String) -> void:
	if _js:
		_js.set_class_of(_key, name, not has_class(name))

func set_style(name: String, value: String) -> void:
	if _js:
		_js.set_style_of(_key, name, value)

func remove_style(name: String) -> void:
	if _js:
		_js.remove_style_of(_key, name)

func set_inner_html(html: String) -> void:
	if _js:
		_js.set_html_of(_key, html, false)

func append_html(html: String) -> void:
	if _js:
		_js.set_html_of(_key, html, true)

func remove() -> void:
	if _js:
		_js.remove_element(_key)

func query(selector: String) -> RefCounted:
	return _panel.found(_js.find_one(_key, selector), selector) if _js else null

func query_all(selector: String) -> Array:
	return _panel.found_all(_js.find_all(_key, selector), selector) if _js else []

func closest(selector: String) -> RefCounted:
	return _panel.found(_js.find_closest(_key, selector), selector) if _js else null

func focus() -> void:
	if _js and _js.can_focus(_key) and _panel.grab(false):
		_js.focus_on(_key)

func blur() -> void:
	if has_focus():
		_js.lose()

func has_focus() -> bool:
	return _js != null and _js.focused() == _key

func get_rect() -> Rect2:
	if not _js:
		return Rect2()
	_panel.update()
	var numbers: PackedFloat64Array = str(_js.rect_of(_key)).split_floats(" ")
	return Rect2(numbers[0], numbers[1], numbers[2], numbers[3])

func scroll_into_view() -> void:
	if _js:
		_js.scroll_to(_key)
