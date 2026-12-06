extends SceneTree
# Experiment P4: what does our drawing scheme cost? Each scenario runs alone;
# "static" keeps the commands, "rebuild" clears and re-records them every frame.

const FRAMES := 180
const WARMUP := 60
var rs := RenderingServer
var font: FontFile
var shader_mat: ShaderMaterial
var items: Array[RID] = []

func _initialize() -> void:
	DisplayServer.window_set_vsync_mode(DisplayServer.VSYNC_DISABLED)
	Engine.max_fps = 0
	font = FontFile.new()
	font.data = FileAccess.get_file_as_bytes("res://addons/hudml/fonts/NotoSans-Regular.ttf")
	font.hinting = TextServer.HINTING_NONE
	shader_mat = ShaderMaterial.new()
	shader_mat.shader = load("res://tests/round_clip.gdshader")
	print("renderer: ", rs.get_current_rendering_method(), " / ", rs.get_current_rendering_driver_name(), "  gpu: ", rs.get_video_adapter_name())
	await _measure("empty", func(): pass)
	await _measure("3000 rects", _rects.bind(3000))
	await _measure("300 clipped items x 5 rects", _clipped.bind(300, false))
	await _measure("200 shader-clip items x 5 rects", _clipped.bind(200, true))
	await _measure("200 triangle arrays", _triangles.bind(200, 1))
	await _measure("1 merged array (200 shapes)", _triangles.bind(1, 200))
	await _measure("1500 glyphs", _glyphs.bind(1500))
	await _measure("HUD-like mix", _mix)
	quit()

func _item() -> RID:
	var it := rs.canvas_item_create()
	rs.canvas_item_set_parent(it, root.get_world_2d().canvas)
	items.append(it)
	return it

func _clear() -> void:
	for it in items:
		rs.free_rid(it)
	items.clear()

func _measure(name: String, build: Callable) -> void:
	for rebuild: bool in [false, true]:
		if name == "empty" and rebuild:
			continue
		build.call()
		var frames := PackedFloat64Array()
		var cpu := PackedFloat64Array()
		var gpu := PackedFloat64Array()
		var record := PackedFloat64Array()
		rs.viewport_set_measure_render_time(root.get_viewport_rid(), true)
		for i in FRAMES + WARMUP:
			var t0 := Time.get_ticks_usec()
			if rebuild:
				_clear()
				build.call()
			var t1 := Time.get_ticks_usec()
			await process_frame
			if i >= WARMUP:
				frames.append((Time.get_ticks_usec() - t0) / 1000.0)
				record.append((t1 - t0) / 1000.0)
				cpu.append(rs.viewport_get_measured_render_time_cpu(root.get_viewport_rid()))
				gpu.append(rs.viewport_get_measured_render_time_gpu(root.get_viewport_rid()))
		var calls := rs.get_rendering_info(RenderingServer.RENDERING_INFO_TOTAL_DRAW_CALLS_IN_FRAME)
		print("%-34s %-8s frame %6.2f  record %5.2f  render-cpu %5.2f  gpu %5.2f ms  draw calls %d" % [name, "rebuild" if rebuild else "static", _median(frames), _median(record), _median(cpu), _median(gpu), calls])
		_clear()

func _median(a: PackedFloat64Array) -> float:
	a.sort()
	return a[a.size() / 2]

func _rects(n: int) -> void:
	var it := _item()
	for i in n:
		rs.canvas_item_add_rect(it, Rect2((i * 37) % 1200, (i * 53) % 680, 30, 20), Color.from_hsv((i % 100) / 100.0, 0.5, 0.8))

func _clipped(n: int, use_shader: bool) -> void:
	for i in n:
		var it := _item()
		var r := Rect2(0, 0, 50, 50)
		rs.canvas_item_set_transform(it, Transform2D(0, Vector2((i % 24) * 53, (i / 24) * 53)))
		if use_shader:
			rs.canvas_item_set_material(it, shader_mat.get_rid())
			rs.canvas_item_set_instance_shader_parameter(it, &"clip_rect", Vector4(0, 0, 50, 50))
			rs.canvas_item_set_instance_shader_parameter(it, &"clip_radii", Vector4(8, 4, 12, i % 20))
		else:
			rs.canvas_item_set_custom_rect(it, true, r)
			rs.canvas_item_set_clip(it, true)
		for k in 5:
			rs.canvas_item_add_rect(it, Rect2(k * 8, k * 8, 40, 40), Color.from_hsv(k / 5.0, 0.5, 0.8))

func _triangles(arrays: int, shapes: int) -> void:
	# A rounded rectangle with a feathered edge is about 64 vertices: 32 solid + 32 transparent.
	var it := _item()
	for a in arrays:
		var pts := PackedVector2Array()
		var cols := PackedColorArray()
		var idx := PackedInt32Array()
		for s in shapes:
			var c := Vector2(((a + s) * 61) % 1200 + 30, ((a + s) * 47) % 660 + 30)
			var base := pts.size()
			for v in 32:
				var d := Vector2.from_angle(TAU * v / 32.0)
				pts.append(c + d * 25)
				cols.append(Color(0.3, 0.5, 0.8))
			for v in 32:
				pts.append(c + Vector2.from_angle(TAU * v / 32.0) * 26)
				cols.append(Color(0.3, 0.5, 0.8, 0))
			for v in range(1, 31):
				idx.append_array([base, base + v, base + v + 1])
			for v in 32:
				var w := (v + 1) % 32
				idx.append_array([base + v, base + w, base + 32 + v, base + w, base + 32 + w, base + 32 + v])
		rs.canvas_item_add_triangle_array(it, idx, pts, cols)

func _glyphs(n: int) -> void:
	var it := _item()
	var f: RID = font.get_rids()[0]
	var ts := TextServerManager.get_primary_interface()
	for i in n:
		ts.font_draw_glyph(f, it, 14, Vector2(10 + (i % 120) * 10, 20 + (i / 120) * 20), 36 + i % 60, Color.WHITE)

func _mix() -> void:
	_rects(150)
	_triangles(40, 3)
	_clipped(50, false)
	_clipped(10, true)
	_glyphs(900)
