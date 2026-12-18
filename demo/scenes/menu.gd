extends Control
# A menu for the mouse, the keyboard, a gamepad and a touchscreen.

@onready var menu: HtmlPanel = $Menu

func _ready() -> void:
	menu.dom_event.connect(_on_dom_event)
	menu.loaded.connect(_fill)
	_fill()
	menu.grab_focus()

func _fill() -> void:
	for i in 8:
		menu.query("#saves").append_html('<button class="save">Save %d</button>' % (i + 1))

func _on_dom_event(type: StringName, element: HtmlElement, detail: Dictionary) -> void:
	match type:
		&"input":
			menu.set_data({"status": "%s: %s" % [element.id, detail.value]})
		&"click":
			var button := element.closest("button")
			if not button:
				return
			match button.id:
				"start":
					var hard := "hard" if menu.query("#hard").checked else "normal"
					menu.set_data({"status": "%s, %s mode" % [menu.query("#name").value if menu.query("#name").value else "Wanderer", hard]})
				"quit":
					get_tree().quit()
				_:
					menu.set_data({"status": "Loading " + button.text})
