extends "res://tests/test_base.gd"
# The API for GDScript: elements, data binding, hot reload. Exit code 1 if anything fails.

var loads := [0]
var failures: Array[String] = []

func _run() -> bool:
	panel.loaded.connect(func() -> void: loads[0] += 1)
	panel.load_failed.connect(func(message: String) -> void: failures.append(message))
	await _elements()
	await _data()
	await _events()
	await _drawing()
	_nodes()
	await _hot_reload()
	return true

func _elements() -> void:
	panel.load_file("res://tests/pages/api.html")
	await _frames(3)
	_check("loaded is emitted", loads[0] == 1, str(loads))
	_check("load_failed is not", failures.is_empty())
	_check("a missing page is not loaded", not panel.load_file("res://tests/pages/no.html"))
	_check("load_failed names the file", failures.size() == 1 and failures[0].contains("no.html"), str(failures))
	_check("the old page stays", panel.query("#hp") != null)
	_check("source is the page", panel.source == "res://tests/pages/api.html")

	_check("the same element is the same object", panel.query("#hp") == panel.query("div"))
	_check("get_element_by_id", panel.get_element_by_id("hp") == panel.query("#hp"))
	_check("get_element_by_id finds nothing", panel.get_element_by_id("nope") == null)
	var inner: HtmlElement = panel.query("#inner")
	_check("closest finds an ancestor", inner.closest(".card") == panel.query("#card"))
	_check("closest starts with the element itself", inner.closest("span") == inner)
	_check("closest finds nothing", inner.closest(".item") == null)
	var list: HtmlElement = panel.query("#list")
	_check("query looks inside the element", list.query("span") == null and list.query("li").text == "one")
	list.append_html("<li class='item'>two</li>")
	_check("append_html keeps what was there", list.query_all("li").map(func(e: HtmlElement) -> String: return e.text) == ["one", "two"])
	var first := list.query("li")
	first.remove()
	_check("remove", list.query_all("li").size() == 1 and list.query("li").text == "two")
	_check("is_valid", list.is_valid() and not first.is_valid())
	list.set_inner_html("<li>three</li>")
	_check("set_inner_html", list.query_all("li").size() == 1)
	await _frames(3)
	_check("get_rect", panel.query("#card").get_rect() == Rect2(50, 100, 80, 40), str(panel.query("#card").get_rect()))
	panel.query("#card").set_style("width", "90px")
	_check("get_rect is never out of date", panel.query("#card").get_rect().size.x == 90)

	var deep: HtmlElement = panel.query("#deep")
	var window: Rect2 = panel.query("#scroll").get_rect()
	_check("the test needs scrolling", not window.encloses(deep.get_rect()))
	deep.scroll_into_view()
	await _wait(0.5)
	_check("scroll_into_view", window.encloses(deep.get_rect()), "%s in %s" % [deep.get_rect(), window])
	_check("scrolling does not move the box itself", panel.query("#scroll").get_rect() == window, str(panel.query("#scroll").get_rect()))

func _data() -> void:
	var bar: HtmlElement = panel.query("#bar")
	panel.set_data({"hp": 75, "hp_width": "75px", "is_low": true, "title": "Health", "unused": 1})
	_check("data sets text", panel.query("#hp").text == "75")
	_check("data sets classes", bar.has_class("low"))
	_check("data sets attributes", bar.get_attr("title") == "Health")
	_check("data sets styles", bar.get_rect().size.x == 75)
	panel.set_data({&"hp": 12.5, "is_low": false, "title": null})
	_check("data changes", panel.query("#hp").text == "12.5" and not bar.has_class("low"))
	_check("null removes an attribute", not bar.has_attr("title"))
	_check("other data stays", bar.get_rect().size.x == 75)
	panel.query("#list").set_inner_html("<li data-bind='hp'></li>")
	_check("new elements get data", panel.query("li").text == "12.5")
	panel.set_data({"hp": 5})
	_check("and keep getting it", panel.query("li").text == "5")
	panel.reload()
	_check("data survives a reload", panel.query("#hp").text == "5" and panel.query("#bar").get_rect().size.x == 75)

func _events() -> void:
	panel.dom_event.connect(func(type: StringName, e: HtmlElement, detail: Dictionary) -> void: events.append([type, e, detail]))
	await _move(Vector2(60, 110))
	await _click(Vector2(60, 110))
	var clicks := events.filter(func(e: Array) -> bool: return e[0] == &"click")
	_check("click is reported", clicks.size() == 1)
	if clicks.size() == 1:
		_check("with the element", clicks[0][1] == panel.query("#inner") or clicks[0][1] == panel.query("#card"), clicks[0][1].id)
		_check("and the place", clicks[0][2].get("position") == Vector2(60, 110), str(clicks[0][2]))
		_check("and the button", clicks[0][2].get("button") == MOUSE_BUTTON_LEFT, str(clicks[0][2]))

func _drawing() -> void:
	await _move(Vector2(390, 290))
	await _wait(0.5)
	_check("idle", _is_idle())
	panel.set_data({"hp": 5, "hp_width": "75px"})
	panel.query("#bar").set_style("width", "75px")
	_check("the same values again cost nothing", _is_idle())
	view.size_2d_override = Vector2i(400, 300)
	view.size_2d_override_stretch = true
	await _wait(0.3)
	view.size = Vector2i(800, 600)
	_check("a new window size redraws", not _is_idle())
	view.size = Vector2i(400, 300)
	view.size_2d_override_stretch = false

func _nodes() -> void:
	_check("the panel seems empty", panel.get_child_count() == 0)
	var copy: Control = panel.duplicate()
	_check("a copy has one page inside", copy.get_children(true).filter(func(n: Node) -> bool: return n.is_class("HtmlPanelNative")).size() == 1, str(copy.get_children(true)))
	copy.free()
	var scene := PackedScene.new()
	scene.pack(panel)
	_check("only the panel is saved", scene.get_state().get_node_count() == 1)
	_check("no warning", panel._get_configuration_warnings().is_empty(), str(panel._get_configuration_warnings()))
	var empty := HtmlPanel.new()
	_check("a warning if there is no page", empty._get_configuration_warnings().size() == 1)
	empty.source = "res://no.html"
	_check("a warning if the page is missing", empty._get_configuration_warnings().size() == 1)
	empty.free()

func _hot_reload() -> void:
	DirAccess.make_dir_recursive_absolute("user://hot")
	_write("page.html", "<link rel='stylesheet' href='style.css'><div id='box'>old</div>")
	_write("style.css", "body { margin: 0 } div { height: 50px; background: #f00 }")
	panel.load_file("user://hot/page.html")
	await _wait(0.8)
	_pixel(await _shot(), "hot: at first", Vector2i(300, 30), Color.RED)
	panel.query("#box").text = "by the game"
	var before: int = loads[0]
	_write("style.css", "body { margin: 0 } div { height: 50px; background: #00ff00 }")
	await _wait(1.3)
	_pixel(await _shot(), "hot: new css", Vector2i(300, 30), Color.LIME)
	_check("hot: css does not reload the page", loads[0] == before and panel.query("#box").text == "by the game")
	_write("page.html", "<link rel='stylesheet' href='style.css'><div id='box'>new text</div>")
	await _wait(1.3)
	_check("hot: new html", loads[0] == before + 1 and panel.query("#box").text == "new text", panel.query("#box").text)
	panel.hot_reload = false
	_write("page.html", "<div id='box'>newest</div>")
	await _wait(1.3)
	_check("hot: can be turned off", panel.query("#box").text == "new text")
	panel.hot_reload = true
	panel.load_html("<link rel='stylesheet' href='style.css'><div id='box'>string</div>", "user://hot/x.html")
	await _wait(0.8)
	_write("style.css", "body { margin: 0 } div { height: 50px; background: #00f }")
	await _wait(1.3)
	_pixel(await _shot(), "hot: css of a page from a string", Vector2i(300, 30), Color.BLUE)
	_check("hot: the string page stays", panel.query("#box").text == "string")
	panel.reload()
	_check("reload of a page from a string", panel.query("#box").text == "string")
	for file in ["page.html", "style.css"]:
		DirAccess.remove_absolute("user://hot/" + file)
	DirAccess.remove_absolute("user://hot")

func _write(file: String, text: String) -> void:
	FileAccess.open("user://hot/" + file, FileAccess.WRITE).store_string(text)
