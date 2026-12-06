extends Control
# Hover and click the inventory slots and skill buttons. Each skill costs 8 health.

@onready var hud: HtmlPanel = $Hud
var hp := 72

func _ready() -> void:
	hud.dom_event.connect(_on_dom_event)

func _on_dom_event(type: StringName, element: HtmlElement, _detail: Dictionary) -> void:
	if type != &"click":
		return
	if element.has_class("slot"):
		element.toggle_class("sel")
	elif element.tag == "button":
		hp = hp - 8 if hp > 8 else 100
		hud.query("#hp-val").text = "%d / 100" % hp
		hud.query("#hp-fill").set_style("width", "%d%%" % hp)
