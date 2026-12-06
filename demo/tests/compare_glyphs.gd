extends SceneTree
# Scores each Godot rendering against Chrome, line by line, and builds a magnified sheet.

func _initialize() -> void:
	var dir := ProjectSettings.globalize_path("res://").path_join("../tests/glyphs").simplify_path()
	for scale: int in [1, 2]:
		var ref := Image.load_from_file(dir.path_join("chrome_%dx.png" % scale))
		ref.convert(Image.FORMAT_L8)
		print("scale %d, mean abs difference vs Chrome on ink pixels (0-255), best shift" % scale)
		for method in ["round", "item", "transform"]:
			for hint in ["none", "light"]:
				var img := Image.load_from_file(dir.path_join("godot_%dx_%s_%s.png" % [scale, method, hint]))
				img.convert(Image.FORMAT_L8)
				var parts := PackedStringArray()
				for line in 4:
					parts.append(_score(ref, img, Rect2i(0, (10 + line * 40) * scale, 600 * scale, 40 * scale)))
				print("  %-10s %-6s 13px %s | 13.5px %s | 16px %s | 24px %s" % [method, hint, parts[0], parts[1], parts[2], parts[3]])
		# Sheet: Chrome, then each method, for the 13, 13.5 and 16 px lines.
		var names := ["chrome_%dx" % scale, "godot_%dx_transform_none" % scale, "godot_%dx_transform_light" % scale, "godot_%dx_item_none" % scale, "godot_%dx_round_none" % scale]
		var w := 330 * scale
		var h := 24 * scale
		var zoom := 4 / scale
		var sheet := Image.create(w * zoom, (h * zoom + 4) * names.size() * 2, false, Image.FORMAT_RGB8)
		var y := 0
		for line in [0, 1]:
			for n in names:
				var img := Image.load_from_file(dir.path_join(n + ".png"))
				img.convert(Image.FORMAT_RGB8)
				var crop := img.get_region(Rect2i(0, (18 + line * 40) * scale, w, h))
				crop.resize(w * zoom, h * zoom, Image.INTERPOLATE_NEAREST)
				sheet.blit_rect(crop, Rect2i(Vector2i.ZERO, crop.get_size()), Vector2i(0, y))
				y += h * zoom + 4
		sheet.save_png(dir.path_join("sheet_%dx.png" % scale))
	quit()

func _score(a: Image, b: Image, r: Rect2i) -> String:
	var best := INF
	var shift := Vector2i.ZERO
	for dy in range(-2, 3):
		for dx in range(-1, 2):
			var total := 0.0
			var n := 0
			for y in range(r.position.y + 2, r.end.y - 2):
				for x in range(2, r.size.x - 2):
					var va := a.get_pixel(x, y).r
					var vb := b.get_pixel(x + dx, y + dy).r
					if va > 0.15 or vb > 0.15:
						total += absf(va - vb)
						n += 1
			var s := total / maxi(n, 1) * 255.0
			if s < best:
				best = s
				shift = Vector2i(dx, dy)
	return "%5.1f %s" % [best, shift]
