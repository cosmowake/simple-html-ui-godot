extends "res://tests/test_base.gd"
# End-to-end check of HtmlPanel. Exit code 1 if anything fails.

func _run() -> bool:
	panel.dom_event.connect(func(type: StringName, el: HtmlElement, _detail: Dictionary) -> void: events.append([type, el.id]))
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
	_check("idle page does not process", _is_idle())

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
	_check("idle again after the transition", _is_idle())

	await _wheel(Vector2(250, 190), MOUSE_BUTTON_WHEEL_DOWN, 3)
	await _wait(0.5)
	_check("wheel scrolls the list", _near((await _shot()).get_pixel(250, 190), Color.AQUA) == false)

	panel.load_html("<style>body { margin: 0 } @keyframes k { from { width: 10px } to { width: 100px } } div { height: 50px; background: #f0f; animation: k 300ms linear both }</style><div></div>")
	await _wait(1.0)
	_check("@keyframes", panel.query("div").get_rect().size.x == 100.0, str(panel.query("div").get_rect()))
	panel.load_file("res://tests/pages/basic.html")
	await _frames(5)
	panel.query("#box").set_style("background", "lime")
	panel.size = Vector2(300, 200)
	await _frames(3)
	_pixel(await _shot(), "survives a resize", Vector2i(70, 45), Color.LIME)
	panel.load_html("<body style='margin:0;background:#f0f'></body>", "res://tests/pages/x.html")
	await _frames(3)
	_pixel(await _shot(), "load_html replaces the page", Vector2i(150, 100), Color.MAGENTA)
	_check("elements of the old page are dead, not crashing", label.text == "")
	_check("missing file is reported", not panel.load_file("res://tests/pages/missing.html"))
	await _test_ellipsis()
	return true

func _test_ellipsis() -> void:
	panel.size = Vector2(400, 300)
	panel.load_html("""<style>body { margin: 0; font: 20px/30px sans-serif; color: #fff } div { width: 100px; height: 30px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis } span { color: #f00 }</style>
		<div id="long">HHHHHHHHHHHHHHHH</div><div id="short">HHHH</div><div id="span">H<span>HHHHHHHHHHHHHH</span></div><div id="tiny" style="width: 5px">HHHH</div><div id="clip" style="text-overflow: clip">HHHHHHHHHHHHHHHH</div>""")
	await _frames(5)
	var img := await _shot()
	# The dots are low: above them, at the end of the line, there is nothing.
	_check("long text ends in dots", _ink(img, Rect2i(86, 0, 14, 16)) == 0 and _ink(img, Rect2i(80, 16, 20, 10)) > 5,
		"%d %d" % [_ink(img, Rect2i(86, 0, 14, 16)), _ink(img, Rect2i(80, 16, 20, 10))])
	_check("as much as fits is there", _ink(img, Rect2i(50, 0, 25, 16)) > 30)
	_check("but not if it is turned off", _ink(img, Rect2i(86, 120, 14, 16)) > 10)
	var short_ink := _ink(img, Rect2i(0, 30, 100, 30))
	panel.query("#short").set_style("text-overflow", "clip")
	await _frames(3)
	_check("short text has no dots", _ink(await _shot(), Rect2i(0, 30, 100, 30)) == short_ink)
	var reds := 0
	var greens := 0
	for x in range(20, 100):
		for y in range(60, 90):
			reds += int(img.get_pixel(x, y).r > 0.5 and img.get_pixel(x, y).g < 0.2)
			greens += int(img.get_pixel(x, y).g > 0.5 and x < 75)
	_check("parts keep their color", reds > 100 and greens == 0, "%d %d" % [reds, greens])
	var long: Variant = panel.query("#long")
	long.text = "H"
	await _frames(3)
	_check("the dots go away", _ink(await _shot(), Rect2i(30, 0, 70, 30)) == 0)
	long.text = "IIIIIIIIIIIIIIIIIIIIIIIIIIIIIIIIIII"
	await _frames(3)
	_check("and come back", _ink(await _shot(), Rect2i(90, 0, 10, 14)) == 0 and _ink(await _shot(), Rect2i(10, 0, 60, 16)) > 30)
	long.set_style("width", "200px")
	await _frames(3)
	_check("more room, more text", _ink(await _shot(), Rect2i(100, 0, 70, 16)) > 30)
	_check("and the text is all there", long.text.length() == 35)
