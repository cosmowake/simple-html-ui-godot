extends Control
# Drag things from slot to slot, or click one slot and then another. With a keyboard or gamepad,
# choose a slot and press Enter or A.

const ITEMS := {
	sword = {name = "Sword", kind = "Weapon", about = "Old, but still sharp."},
	shield = {name = "Tide Shield", kind = "Rare armor", about = "It hums near water.", rare = true},
	potion = {name = "Potion", kind = "Drink", about = "Restores 50 health. Tastes like rust."},
	apple = {name = "Apple", kind = "Food", about = "Restores 5 health."},
	key = {name = "Lighthouse Key", kind = "Quest item", about = "The keeper is looking for it."},
	gem = {name = "Gem", kind = "Treasure", about = "Somebody will pay well for this."},
	scroll = {name = "Scroll", kind = "Rare magic", about = "Can be read once.", rare = true},
}

@onready var page: HtmlPanel = $Inventory

# What is in each slot: [name, amount], or nothing.
var slots: Array[Array] = [["sword", 1], ["shield", 1], ["potion", 3], ["apple", 12], [], ["key", 1], ["gem", 4], [], ["scroll", 2]]
var held := -1 # the slot that something is being taken from
var dragging := false # it was picked up by pressing the mouse button, which is still down

func _ready() -> void:
	slots.resize(24)
	page.dom_event.connect(_on_dom_event)
	page.loaded.connect(_fill)
	_fill()
	page.grab_focus()

func _fill() -> void:
	var html := ""
	for i in slots.size():
		html += '<button class="slot" id="slot%d"></button>' % i
	page.query("#slots").set_inner_html(html)
	for i in slots.size():
		_show(i)

func _show(i: int) -> void:
	var slot := page.get_element_by_id("slot%d" % i)
	slot.remove_class("rare")
	if slots[i].is_empty():
		slot.set_inner_html("")
		return
	var amount: int = slots[i][1]
	slot.set_inner_html('<img src="icons/%s.svg">%s' % [slots[i][0], "<span>%d</span>" % amount if amount > 1 else ""])
	if ITEMS[slots[i][0]].has("rare"):
		slot.add_class("rare")

func _on_dom_event(type: StringName, element: HtmlElement, detail: Dictionary) -> void:
	var slot := element.closest(".slot")
	var i := slot.id.trim_prefix("slot").to_int() if slot else -1
	match type:
		&"mouseenter", &"focus":
			if slot:
				_describe(i)
		&"pointerdown":
			if slot and held < 0 and detail.button == MOUSE_BUTTON_LEFT and slots[i]:
				_hold(i)
				dragging = true
				_move_ghost()
		&"pointerup":
			if dragging and i != held: # if it is the same, a click follows
				_put(i)
			elif held >= 0 and not slot:
				_put(-1)
		&"click":
			if not slot:
				return
			if dragging or (held < 0 and slots[i]): # carried until the next click
				dragging = false
				_hold(i)
			elif held >= 0:
				_put(i)

func _hold(i: int) -> void:
	held = i
	page.get_element_by_id("slot%d" % i).add_class("held")
	page.query("#ghost").set_attr("src", "icons/%s.svg" % slots[i][0])

# Puts what is held into a slot, or back if that is -1.
func _put(i: int) -> void:
	var from := held
	held = -1
	dragging = false
	page.query("#ghost").remove_class("visible")
	page.get_element_by_id("slot%d" % from).remove_class("held")
	if i >= 0 and i != from:
		var other := slots[i]
		slots[i] = slots[from]
		slots[from] = other
		_show(from)
		_show(i)
		_describe(i)

func _describe(i: int) -> void:
	var item: Dictionary = ITEMS[slots[i][0]] if slots[i] else {}
	page.set_data({
		"name": item.get("name", ""),
		"kind": item.get("kind", ""),
		"about": item.get("about", ""),
		"rarity": "rare" if item.has("rare") else "",
	})

func _input(event: InputEvent) -> void:
	if held >= 0 and event is InputEventMouseMotion:
		page.query("#ghost").add_class("visible")
		_move_ghost()

func _move_ghost() -> void:
	var at := page.get_local_mouse_position()
	page.query("#ghost").set_style("left", "%dpx" % at.x)
	page.query("#ghost").set_style("top", "%dpx" % at.y)
