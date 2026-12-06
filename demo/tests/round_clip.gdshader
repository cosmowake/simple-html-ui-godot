shader_type canvas_item;
// Coverage of a rounded rectangle, in the item's local space.
instance uniform vec4 clip_rect; // x, y, width, height
instance uniform vec4 clip_radii; // top-left, top-right, bottom-right, bottom-left
varying vec2 local_pos;

void vertex() {
	local_pos = VERTEX;
}

void fragment() {
	vec2 half_size = clip_rect.zw * 0.5;
	vec2 p = local_pos - clip_rect.xy - half_size;
	float r = p.x < 0.0 ? (p.y < 0.0 ? clip_radii.x : clip_radii.w) : (p.y < 0.0 ? clip_radii.y : clip_radii.z);
	vec2 q = abs(p) - half_size + r;
	float d = min(max(q.x, q.y), 0.0) + length(max(q, vec2(0.0))) - r;
	COLOR.a *= clamp(0.5 - d / max(fwidth(d), 0.0001), 0.0, 1.0);
}
