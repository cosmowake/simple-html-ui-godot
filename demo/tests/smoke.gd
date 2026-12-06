extends SceneTree
# Checks that the extension loads and HtmlPanel actually paints pixels.

func _initialize() -> void:
	print("HtmlPanel registered: ", ClassDB.class_exists(&"HtmlPanel"))
	if not ClassDB.class_exists(&"HtmlPanel"):
		quit(1)
		return
	var panel: Control = ClassDB.instantiate(&"HtmlPanel")
	panel.position = Vector2(100, 100)
	panel.size = Vector2(300, 200)
	root.add_child(panel)
	for i in 3:
		await process_frame
	await RenderingServer.frame_post_draw
	var img := root.get_texture().get_image()
	print("inside: ", img.get_pixel(200, 200), "  outside: ", img.get_pixel(50, 50))
	quit(0)
