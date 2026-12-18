class_name HtmlElement
extends RefCounted
## One element of a page shown by an [HtmlPanel].
##
## Get one with [method HtmlPanel.query]. It is safe to keep: once the element or its page is gone,
## reading gives empty values and writing does nothing.

var id: String:
	get: return _native.get_id()

var tag: String:
	get: return _native.get_tag()

## Setting it replaces everything inside the element.
var text: String:
	get: return _native.get_text()
	set(value): _native.set_text(value)

## What is in a text field, or has been chosen with a slider or a list.
var value: String:
	get: return _native.get_value()
	set(value): _native.set_value(value)

## Whether a checkbox or radio button is on.
var checked: bool:
	get: return _native.get_checked()
	set(value): _native.set_checked(value)

var _panel: HtmlPanel
var _native: Variant # HtmlElementNative; see HtmlPanel for why that cannot be written here

func _init(panel: HtmlPanel, native: RefCounted) -> void:
	_panel = panel
	_native = native

## False once the element or its page is gone.
func is_valid() -> bool:
	return _native.is_valid()

func has_attr(name: String) -> bool:
	return _native.has_attr(name)

func get_attr(name: String) -> String:
	return _native.get_attr(name)

func set_attr(name: String, value: String) -> void:
	_native.set_attr(name, value)

func remove_attr(name: String) -> void:
	_native.remove_attr(name)

func has_class(name: String) -> bool:
	return _native.has_class(name)

func add_class(name: String) -> void:
	_native.add_class(name)

func remove_class(name: String) -> void:
	_native.remove_class(name)

func toggle_class(name: String) -> void:
	_native.toggle_class(name)

## Sets a CSS property, like [code]set_style("width", "75%")[/code].
func set_style(name: String, value: String) -> void:
	_native.set_style(name, value)

func remove_style(name: String) -> void:
	_native.remove_style(name)

## Replaces everything inside the element. Use [method String.xml_escape] on text that players write.
func set_inner_html(html: String) -> void:
	_native.set_inner_html(html)
	_contents_changed()

## Adds to what is inside the element.
func append_html(html: String) -> void:
	_native.append_html(html)
	_contents_changed()

## Takes the element out of the page for good.
func remove() -> void:
	_native.remove()

## The first element inside this one that matches a CSS selector, or null.
func query(selector: String) -> HtmlElement:
	return _wrap(_native.query(selector))

func query_all(selector: String) -> Array[HtmlElement]:
	var found: Array = _native.query_all(selector)
	var out: Array[HtmlElement] = []
	out.assign(found.map(_wrap))
	return out

## The nearest element that matches a CSS selector, starting with this one and going outward. Good
## for events: a click on an icon inside a button is a click on the icon.
func closest(selector: String) -> HtmlElement:
	return _wrap(_native.closest(selector))

## Lets the keyboard and gamepad work on this element. Does nothing if it cannot have the focus, like
## plain text or a disabled button.
func focus() -> void:
	_native.focus()

func blur() -> void:
	_native.blur()

func has_focus() -> bool:
	return _native.has_focus()

## Where the element is inside the panel.
func get_rect() -> Rect2:
	return _native.get_rect()

## Scrolls whatever the element is in until it can be seen.
func scroll_into_view() -> void:
	_native.scroll_into_view()

func _wrap(native: RefCounted) -> HtmlElement:
	return _panel._wrap(native) if native else null

func _contents_changed() -> void:
	if is_instance_valid(_panel):
		_panel._contents_changed()
