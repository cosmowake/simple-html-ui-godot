extends SceneTree
# Experiment P3: draw glyph ids and positions produced by Blitz with Godot's own font rasterizer.
# How to get a fractional pixel size out of an API that only takes integer sizes:
#   round     - nearest integer size (wrong size, baseline for comparison)
#   item      - 4x size, oversampling 1/4, canvas item scaled by 1/4
#   transform - next integer size, the rest of the scale inside the font itself
const METHODS := ["round", "item", "transform"]
var ts: TextServer
var bytes: PackedByteArray

func _initialize() -> void:
	ts = TextServerManager.get_primary_interface()
	print("text server: ", ts.get_name())
	bytes = FileAccess.get_file_as_bytes("res://addons/hudml/fonts/NotoSans-Regular.ttf")
	var runs: Array = JSON.parse_string(FileAccess.get_file_as_string("res://tests/glyphs.json"))
	var out := ProjectSettings.globalize_path("res://").path_join("../tests/glyphs").simplify_path()
	for scale: float in [1.0, 2.0]:
		for hint: int in [TextServer.HINTING_NONE, TextServer.HINTING_LIGHT]:
			for method: String in METHODS:
				var vp := SubViewport.new()
				vp.size = Vector2i(600, 180) * int(scale)
				vp.render_target_update_mode = SubViewport.UPDATE_ALWAYS
				var bg := ColorRect.new()
				bg.color = Color("14181f")
				bg.size = vp.size
				vp.add_child(bg)
				var canvas := Node2D.new()
				vp.add_child(canvas)
				root.add_child(vp)
				for run: Dictionary in runs:
					if run.scale == scale:
						_draw_run(canvas, run, method, hint)
				for i in 4:
					await process_frame
				await RenderingServer.frame_post_draw
				var name := "godot_%dx_%s_%s.png" % [scale, method, "none" if hint == TextServer.HINTING_NONE else "light"]
				vp.get_texture().get_image().save_png(out.path_join(name))
				vp.queue_free()
	print("saved to ", out)
	quit()

func _font(hint: int, subpixel: int, scale: float) -> RID:
	var f := ts.create_font()
	ts.font_set_data(f, bytes)
	ts.font_set_hinting(f, hint)
	ts.font_set_antialiasing(f, TextServer.FONT_ANTIALIASING_GRAY)
	ts.font_set_subpixel_positioning(f, subpixel)
	if scale != 1.0:
		ts.font_set_transform(f, Transform2D(Vector2(scale, 0), Vector2(0, scale), Vector2.ZERO))
	return f

func _draw_run(parent: Node2D, run: Dictionary, method: String, hint: int) -> void:
	var node := Node2D.new()
	parent.add_child(node)
	var px: float = run.size
	var size := int(round(px))
	var font: RID
	var k := 1.0
	var os := 1.0
	match method:
		"round":
			font = _font(hint, TextServer.SUBPIXEL_POSITIONING_ONE_QUARTER, 1.0)
		"item":
			size = int(round(px * 4.0))
			k = 0.25
			os = 0.25
			font = _font(hint, TextServer.SUBPIXEL_POSITIONING_DISABLED, 1.0)
		"transform":
			size = int(ceil(px))
			font = _font(hint, TextServer.SUBPIXEL_POSITIONING_ONE_QUARTER, px / size)
	node.scale = Vector2(k, k)
	for g: Array in run.glyphs:
		var pos := Vector2(g[1], g[2])
		pos.y = round(pos.y)
		if method == "item":
			pos.x = round(pos.x) # sub-pixel variants are chosen in item space, so they are useless here
		ts.font_draw_glyph(font, node.get_canvas_item(), size, pos / k, int(g[0]), Color.WHITE, os)
