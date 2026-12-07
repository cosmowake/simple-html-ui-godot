extends Node3D
# A lock in the 3D world: look at it and click. The code is 4510. Escape lets go of the mouse.

@onready var lock: HtmlWorldPanel = $Lock
@onready var player: Node3D = $Player
@onready var camera: Camera3D = $Player/Camera

var code := ""

func _ready() -> void:
	lock.page.dom_event.connect(_on_dom_event)
	lock.page.loaded.connect(_fill)
	_fill()
	if get_viewport() == get_tree().root:
		Input.mouse_mode = Input.MOUSE_MODE_CAPTURED

func _fill() -> void:
	for key: String in ["1", "2", "3", "4", "5", "6", "7", "8", "9", "x", "0", "ok"]:
		lock.page.query("#keys").append_html('<button data-key="%s">%s</button>' % [key, key.to_upper()])

func _on_dom_event(type: StringName, element: HtmlElement, _detail: Dictionary) -> void:
	var key := element.closest("button")
	if type != &"click" or not key:
		return
	var state := ""
	match key.get_attr("data-key"):
		"x":
			code = ""
		"ok":
			state = "right" if code == "4510" else "wrong"
			code = "OPEN" if state == "right" else ""
			if state == "right":
				create_tween().tween_property($Door, "position:y", 4.4, 1.0).set_trans(Tween.TRANS_CUBIC)
		var digit:
			if code.length() < 4:
				code += digit
	lock.page.set_data({"code": code, "state": state})

func _unhandled_input(event: InputEvent) -> void:
	if event.is_action_pressed("ui_cancel"):
		Input.mouse_mode = Input.MOUSE_MODE_VISIBLE
	elif event is InputEventMouseButton and event.pressed and Input.mouse_mode == Input.MOUSE_MODE_VISIBLE and get_viewport() == get_tree().root:
		Input.mouse_mode = Input.MOUSE_MODE_CAPTURED
	elif event is InputEventMouseMotion and Input.mouse_mode == Input.MOUSE_MODE_CAPTURED:
		var motion: InputEventMouseMotion = event
		player.rotate_y(motion.relative.x * -0.002)
		camera.rotation.x = clampf(camera.rotation.x - motion.relative.y * 0.002, -1.4, 1.4)

func _physics_process(delta: float) -> void:
	if Input.mouse_mode != Input.MOUSE_MODE_CAPTURED:
		return
	var walk := Vector3(
		float(Input.is_physical_key_pressed(KEY_D)) - float(Input.is_physical_key_pressed(KEY_A)), 0.0,
		float(Input.is_physical_key_pressed(KEY_S)) - float(Input.is_physical_key_pressed(KEY_W)))
	player.position += player.basis * walk.normalized() * 3.0 * delta
	player.position = player.position.clamp(Vector3(-3.5, 1.6, -2.2), Vector3(3.5, 1.6, 5.0))
