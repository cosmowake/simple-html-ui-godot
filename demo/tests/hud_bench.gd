extends SceneTree
# Screenshots the HUD page and measures what it costs (stage 1, S9).

func _initialize() -> void:
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
	root.size = Vector2i(1280, 720)
	RenderingServer.set_default_clear_color(Color("3a4a5a"))
	var panel := HtmlPanel.new()
	panel.size = Vector2(1280, 720)
	root.add_child(panel)
	var t := Time.get_ticks_usec()
	panel.load_file("res://ui/hud.html")
	print("load_file: %.1f ms" % ((Time.get_ticks_usec() - t) / 1000.0))
	await process_frame
	await process_frame
	print("first frame (layout, list, Godot): %s ms" % panel.get_timings())
	for i in 10:
		await process_frame
	await RenderingServer.frame_post_draw
	root.get_texture().get_image().save_png(ProjectSettings.globalize_path("res://").path_join("../tests/pages/hud_godot.png"))
	print("draw calls: ", RenderingServer.get_rendering_info(RenderingServer.RENDERING_INFO_TOTAL_DRAW_CALLS_IN_FRAME), "  idle: ", not panel.get_child(0, true).is_processing())
	var hp: Variant = panel.query("#hp-val")
	var fill: Variant = panel.query("#hp-fill")
	var slot: Variant = panel.query(".slot")
	var qty: Array = panel.query_all(".qty")
	await _measure(panel, "nothing", func(_i: int) -> void: pass)
	await _measure(panel, "one text", func(i: int) -> void: hp.text = "%d / 100" % (i % 100))
	await _measure(panel, "one class", func(_i: int) -> void: slot.toggle_class("sel"))
	await _measure(panel, "bar transition", func(i: int) -> void: if i % 20 == 0: fill.set_style("width", "%d%%" % (i * 7 % 100)))
	await _measure(panel, "40 texts", func(i: int) -> void: for k in qty.size(): qty[k].text = str((i + k) % 100))
	quit()

func _measure(panel: HtmlPanel, name: String, change: Callable) -> void:
	var total: Array[float] = []
	var parts := [[], [], []]
	var updates := 0
	for i in 240:
		change.call(i)
		await process_frame
		if i < 40:
			continue
		var p: Vector3 = panel.get_timings() if panel.get_child(0, true).is_processing() else Vector3.ZERO
		updates += int(p != Vector3.ZERO)
		total.append(p.x + p.y + p.z)
		for k in 3:
			parts[k].append(p[k])
	total.sort()
	for k in 3:
		parts[k].sort()
	print("%-16s total %.2f ms (p95 %.2f) = layout %.2f + list %.2f + Godot %.2f   updated %d/200 frames" % [name, total[100], total[190], parts[0][100], parts[1][100], parts[2][100], updates])
