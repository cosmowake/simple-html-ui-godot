@tool
@icon("res://addons/simple_html_ui/icon.svg")
class_name HtmlWorldPanel
extends Node3D
## Shows an HTML page in the 3D world: a screen, a sign, a health bar above a head.
##
## Change the page through [member page]. Players use it with the mouse, or, while the mouse is
## captured, by looking at it.
## [codeblock]
## $Terminal.page.set_data({"door": "locked"})
## $Terminal.page.dom_event.connect(_on_dom_event)
## [/codeblock]

const _SHADER := "
shader_type spatial;
render_mode unshaded, shadows_disabled, %s;

uniform sampler2D page : filter_linear, repeat_disable;

void vertex() {
	%s
}

void fragment() {
	// A viewport has its colors already multiplied with alpha.
	vec4 c = texture(page, UV);
	vec3 rgb = c.rgb / max(c.a, 0.001);
	if (!OUTPUT_IS_SRGB) {
		rgb = mix(pow((rgb + 0.055) / 1.055, vec3(2.4)), rgb / 12.92, lessThan(rgb, vec3(0.04045)));
	}
	ALBEDO = rgb;
	ALPHA = c.a;
}
"
const _FACE_THE_CAMERA := "MODELVIEW_MATRIX = VIEW_MATRIX * mat4(
		INV_VIEW_MATRIX[0] * length(MODEL_MATRIX[0].xyz),
		INV_VIEW_MATRIX[1] * length(MODEL_MATRIX[1].xyz),
		INV_VIEW_MATRIX[2] * length(MODEL_MATRIX[2].xyz), MODEL_MATRIX[3]);"

# The panels in the world, and the one that the pointer is on.
static var _all: Array[HtmlWorldPanel] = []
static var _pointed: HtmlWorldPanel
static var _last_event := 0
static var _last_frame := 0
static var _shaders: Dictionary[String, Shader] = {}

## The page to show.
@export_file("*.html") var source := "":
	set(value):
		source = value
		page.source = value

## The size of the page, in pixels.
@export var page_size := Vector2i(800, 600):
	set(value):
		page_size = value.max(Vector2i.ONE)
		_resize()

## The size of one of these pixels in the world.
@export var pixel_size := 0.002:
	set(value):
		pixel_size = value
		_resize()

## Makes the page sharper from close up, without making it bigger.
@export_range(0.25, 4.0) var resolution_scale := 1.0:
	set(value):
		resolution_scale = value
		_resize()

## The page always faces the camera.
@export var billboard := false:
	set(value):
		billboard = value
		_make_shader()

## The page can be seen from behind, mirrored.
@export var double_sided := false:
	set(value):
		double_sided = value
		_make_shader()

@export_group("Input")
## Players can click the page.
@export var interactive := true
## How near the camera has to be. 0 is any distance.
@export var max_distance := 0.0
## Physics bodies that a player cannot click through.
@export_flags_3d_physics var blocked_by := 1

## The page: change it with [method HtmlPanel.query] or [method HtmlPanel.set_data].
var page := HtmlPanel.new()

var _view := SubViewport.new()
var _quad := MeshInstance3D.new()
var _pointer := Vector2.INF # where it was on the page
var _pressed := false

func _init() -> void:
	_view.transparent_bg = true
	_view.disable_3d = true
	_view.size_2d_override_stretch = true
	_view.render_target_update_mode = SubViewport.UPDATE_ONCE
	_view.add_child(page)
	add_child(_view, false, INTERNAL_MODE_FRONT)
	_quad.mesh = QuadMesh.new()
	_quad.material_override = ShaderMaterial.new()
	add_child(_quad, false, INTERNAL_MODE_FRONT)
	_resize()
	_make_shader()
	if page._native:
		page._native.connect(&"drawn", _on_drawn)

func _ready() -> void:
	(_quad.material_override as ShaderMaterial).set_shader_parameter(&"page", _view.get_texture())
	var playing := not Engine.is_editor_hint()
	set_process(playing)
	set_process_input(playing)
	set_process_unhandled_input(playing)

func _enter_tree() -> void:
	_all.append(self)

func _exit_tree() -> void:
	_all.erase(self)
	if _pointed == self:
		_leave()

func _get_configuration_warnings() -> PackedStringArray:
	return page._get_configuration_warnings()

## Puts the pointer on whatever panel is at this place of the screen, and returns it, or null. This
## happens by itself with a mouse; use it if your game points in some other way.
static func aim(viewport: Viewport, screen_position: Vector2) -> HtmlWorldPanel:
	var hit := _find(viewport, screen_position)
	var panel: HtmlWorldPanel = hit[0] if hit else null
	if _pointed and _pointed != panel:
		_pointed._leave()
	if panel:
		var at: Vector2 = hit[1]
		panel._point(at)
	return panel

# The nearest panel there, and where on its page; or nothing.
static func _find(viewport: Viewport, screen_position: Vector2) -> Array:
	var camera := viewport.get_camera_3d()
	if not camera:
		return []
	var origin := camera.project_ray_origin(screen_position)
	var direction := camera.project_ray_normal(screen_position)
	var nearest := INF
	var found := []
	for panel in _all:
		if not panel.interactive or not panel.is_visible_in_tree() or panel.get_world_3d() != camera.get_world_3d():
			continue
		var to_world := panel.global_transform
		if panel.billboard:
			to_world.basis = camera.global_basis.orthonormalized().scaled_local(to_world.basis.get_scale())
		if is_zero_approx(to_world.basis.determinant()):
			continue
		var from := to_world.affine_inverse() * origin
		var along := to_world.basis.inverse() * direction
		if is_zero_approx(along.z) or (from.z < 0.0 and not panel.double_sided):
			continue
		var distance := -from.z / along.z # along has the length that direction has in the world: 1
		if distance < 0.0 or distance >= nearest or (panel.max_distance > 0.0 and distance > panel.max_distance):
			continue
		var at := from + along * distance
		var pixel := Vector2(at.x, -at.y) / panel.pixel_size + Vector2(panel.page_size) / 2.0
		if Rect2(Vector2.ZERO, panel.page_size).has_point(pixel):
			nearest = distance
			found = [panel, pixel]
	if found.is_empty():
		return []
	var mask: int = found[0].blocked_by
	if mask:
		# Not quite to the panel: it may be flush with the thing that it is on.
		var end := origin + direction * maxf(nearest - 0.02, 0.0)
		var ray := PhysicsRayQueryParameters3D.create(origin, end, mask)
		if camera.get_world_3d().direct_space_state.intersect_ray(ray):
			return []
	return found

# While the mouse is captured, players point with the middle of the screen.
static func _aimed_at(viewport: Viewport, position: Vector2) -> Vector2:
	return viewport.get_visible_rect().get_center() if Input.mouse_mode == Input.MOUSE_MODE_CAPTURED else position

func _process(_delta: float) -> void:
	# Once a frame, however many panels there are. They can move past the pointer as well.
	if Input.mouse_mode == Input.MOUSE_MODE_CAPTURED and _last_frame != Engine.get_process_frames():
		_last_frame = Engine.get_process_frames()
		aim(get_viewport(), _aimed_at(get_viewport(), Vector2.ZERO))

# Keys for the page that is in use, before the game gets them.
func _input(event: InputEvent) -> void:
	if not (event is InputEventKey or event is InputEventJoypadButton or event is InputEventJoypadMotion):
		return
	if page.get_focused_element() and not get_viewport().gui_get_focus_owner():
		_view.push_input(event)
		if _view.is_input_handled():
			get_viewport().set_input_as_handled()

func _unhandled_input(event: InputEvent) -> void:
	# Once for an event, however many panels there are.
	var id := event.get_instance_id() ^ Engine.get_process_frames()
	if _last_event == id or not event.get(&"position") is Vector2:
		return
	_last_event = id
	var viewport := get_viewport()
	var place: Vector2 = event.get(&"position")
	var panel := aim(viewport, _aimed_at(viewport, place))
	var touch := event as InputEventScreenTouch
	var button := event as InputEventMouseButton
	if (touch and touch.pressed) or (button and button.pressed and button.button_index == MOUSE_BUTTON_LEFT):
		for other in _all:
			if other != panel:
				other.page.release_focus()
	if panel:
		if not event is InputEventMouseMotion:
			panel._send(event)
	elif touch or button:
		for other in _all:
			if other._pressed: # let go of somewhere else
				other._send(event)

func _point(at: Vector2) -> void:
	if _pointed != self:
		_pointed = self
		_view.notify_mouse_entered()
	if at.distance_squared_to(_pointer) < 0.01:
		return
	var event := InputEventMouseMotion.new()
	event.position = at
	event.global_position = at
	event.button_mask = MOUSE_BUTTON_MASK_LEFT if _pressed else (0 as MouseButtonMask)
	_pointer = at
	_view.push_input(event, true)

func _leave() -> void:
	_pointed = null
	_pointer = Vector2.INF
	_view.notify_mouse_exited()

func _send(original: InputEvent) -> void:
	var event: InputEvent = original.duplicate()
	var at := _pointer if _pointer.is_finite() else Vector2(-1, -1)
	event.set(&"position", at)
	var button := event as InputEventMouseButton
	if button:
		button.global_position = at
		if button.button_index == MOUSE_BUTTON_LEFT:
			_pressed = button.pressed
	_view.push_input(event, true)
	if _view.gui_get_hovered_control():
		get_viewport().set_input_as_handled()

func _on_drawn() -> void:
	_view.render_target_update_mode = SubViewport.UPDATE_ONCE

func _resize() -> void:
	page.size = page_size
	_view.size_2d_override = page_size
	_view.size = Vector2(page_size) * resolution_scale
	var size := Vector2(page_size) * pixel_size
	(_quad.mesh as QuadMesh).size = size
	# A billboard can be anywhere in here, however it is turned.
	_quad.custom_aabb = AABB(Vector3.ONE * size.length() / -2.0, Vector3.ONE * size.length())
	_on_drawn()

func _make_shader() -> void:
	var code := _SHADER % ["cull_disabled" if double_sided else "cull_back", _FACE_THE_CAMERA if billboard else ""]
	if not _shaders.has(code):
		_shaders[code] = Shader.new()
		_shaders[code].code = code
	(_quad.material_override as ShaderMaterial).shader = _shaders[code]
