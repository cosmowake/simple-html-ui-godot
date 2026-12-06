extends SceneTree
# HtmlPanel redraws only what changed. After every change it must look just like a panel that
# started out that way. Exit code 1 if anything differs.

const SIZE := Vector2i(1280, 720)

func _initialize() -> void:
	quit(0 if await _run() else 1)

func _run() -> bool:
	var view := _view()
	var panel: Variant = _panel(view)
	await _wait(0.5)
	var before := await _shot(view)
	var steps: Array[Callable] = [
		func(p: Variant) -> void: p.query("#hp-val").text = "7 / 100",
		func(p: Variant) -> void: p.query("#hp-fill").set_style("width", "20%"),
		func(p: Variant) -> void: for q: Variant in p.query_all(".qty"): q.text = "88",
		func(p: Variant) -> void: p.query(".slot").toggle_class("sel"),
		func(p: Variant) -> void: p.query(".slot").set_style("opacity", "0.5"),
		func(p: Variant) -> void: p.query(".slot").set_style("transform", "rotate(20deg)"),
		func(p: Variant) -> void: p.query("#hp-val").set_inner_html("<b>много</b> <i>жизней</i>"),
		func(p: Variant) -> void: p.query("#hp-val").set_style("display", "none"),
		func(p: Variant) -> void: p.query("#hp-val").set_style("display", "block"),
		func(p: Variant) -> void: p.query("body").set_style("background", "radial-gradient(#234, #000)"),
	]
	var ok := true
	for i in steps.size():
		steps[i].call(panel)
		await _wait(0.6)
		var now := await _shot(view)
		var fresh_view := _view()
		var fresh: Variant = _panel(fresh_view)
		for k in i + 1:
			steps[k].call(fresh)
		await _wait(0.6)
		var wrong := _different(now, await _shot(fresh_view))
		var changed := _different(now, before)
		print("%s: step %d changed %d pixels, %d are wrong" % ["FAIL" if wrong or not changed else "ok", i, changed, wrong])
		ok = ok and wrong == 0 and changed > 0
		before = now
		fresh_view.free()
	print("redraw test: ", "ok" if ok else "FAILED")
	return ok

func _view() -> SubViewport:
	var view := SubViewport.new()
	view.size = SIZE
	view.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	root.add_child(view)
	return view

func _panel(view: SubViewport) -> Variant:
	var panel: Variant = ClassDB.instantiate("HtmlPanel")
	panel.size = SIZE
	view.add_child(panel)
	panel.load_file("res://ui/hud.html")
	return panel

func _wait(seconds: float) -> void:
	await create_timer(seconds).timeout

func _shot(view: SubViewport) -> Image:
	await process_frame
	RenderingServer.force_draw(false)
	var img := view.get_texture().get_image()
	img.convert(Image.FORMAT_RGB8)
	return img

func _different(a: Image, b: Image) -> int:
	var x := a.get_data()
	var y := b.get_data()
	var n := 0
	for i in range(0, x.size(), 3):
		n += int(absi(x[i] - y[i]) > 2 or absi(x[i + 1] - y[i + 1]) > 2 or absi(x[i + 2] - y[i + 2]) > 2)
	return n
