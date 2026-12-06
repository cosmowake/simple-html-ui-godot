extends SceneTree
# Draws the reference pages and compares them with screenshots from Chrome in tests/pages/ref.
# Writes <page>_godot.png, and <page>_sheet.png with Chrome on the left and Godot on the right.

const SIZE := Vector2i(640, 480)

func _initialize() -> void:
	var out := ProjectSettings.globalize_path("res://").path_join("../tests/pages/ref").simplify_path()
	for file in DirAccess.get_files_at("res://tests/pages/ref"):
		if file.get_extension() != "html":
			continue
		var name := file.get_basename()
		var view := SubViewport.new()
		view.size = SIZE
		view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
		root.add_child(view)
		var panel := HtmlPanel.new()
		panel.size = SIZE
		view.add_child(panel)
		panel.load_file("res://tests/pages/ref/" + file)
		for i in 8:
			await process_frame
		RenderingServer.force_draw(false)
		var img := view.get_texture().get_image()
		img.convert(Image.FORMAT_RGB8)
		img.save_png(out.path_join(name + "_godot.png"))
		var ref := Image.load_from_file(out.path_join(name + "_chrome.png"))
		if ref:
			ref.convert(Image.FORMAT_RGB8)
			var sheet := Image.create(SIZE.x * 2 + 8, SIZE.y, false, Image.FORMAT_RGB8)
			sheet.blit_rect(ref, Rect2i(Vector2i.ZERO, SIZE), Vector2i.ZERO)
			sheet.blit_rect(img, Rect2i(Vector2i.ZERO, SIZE), Vector2i(SIZE.x + 8, 0))
			sheet.save_png(out.path_join(name + "_sheet.png"))
			print("%-12s mean difference from Chrome %.2f of 255" % [name, _difference(ref, img)])
		view.free()
	quit()

func _difference(a: Image, b: Image) -> float:
	var x := a.get_data()
	var y := b.get_data()
	var sum := 0
	for i in x.size():
		sum += absi(x[i] - y[i])
	return float(sum) / x.size()
