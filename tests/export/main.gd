extends Node
# Checks that a page finds everything it uses. This is also run in an exported game.

var panel := HtmlPanel.new()
var failed := 0

func _ready() -> void:
	panel.size = Vector2(800, 600)
	add_child(panel)
	_check("page", panel.load_file("res://ui/page.html"))
	for i in 5:
		await get_tree().process_frame
	_size("stylesheet", "#linked", Vector2(123, 10))
	_size("@import", "#imported", Vector2(45, 10))
	_size("stylesheet by its full path", "#themed", Vector2(67, 10))
	_size("image", "#png", Vector2(20, 10))
	_size("image by its full path", "#full", Vector2(20, 10))
	_size("svg", "#svg", Vector2(24, 12))
	_check("font", _rect("#with").size.x > _rect("#without").size.x + 2.0, "%s %s" % [_rect("#with"), _rect("#without")])
	var files: PackedStringArray = panel._native.get_files()
	_check("background", files.has("res://shared/back.png"), str(files))
	_check("excluded page stays out", OS.has_feature("editor") or not FileAccess.file_exists("res://drafts/draft.html"))
	_check("ignored folder stays out", OS.has_feature("editor") or not FileAccess.file_exists("res://ignored/page.html"))
	# Not named in any page:
	panel.query("#later").set_attr("src", "later.png")
	panel.query("#later2").set_attr("src", "res://shared/compressed.png")
	for i in 5:
		await get_tree().process_frame
	_size("image set by a script", "#later", Vector2(20, 10))
	_size("image that Godot compressed", "#later2", Vector2(16, 16))
	print("GAME: ", "FAILED" if failed else "OK")
	get_tree().quit(1 if failed else 0)

func _rect(selector: String) -> Rect2:
	return panel.query(selector).get_rect()

func _size(what: String, selector: String, want: Vector2) -> void:
	_check(what, _rect(selector).size == want, str(_rect(selector)))

func _check(what: String, ok: bool, info := "") -> void:
	if not ok:
		failed += 1
		print("FAIL  ", what, "  ", info)
