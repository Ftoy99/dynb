// one piece of coral (or its shadow) in the bake: a box around p0..p1
uniform vec2 view;
layout(location = 0) in vec4 a; // p0, p1 (units of 1440 per screen height, y down); p1 gives the direction
layout(location = 1) in vec4 b; // radius at p0, at p1, kind, seed
layout(location = 2) in vec4 c; // colour, height 0..1 (shadow: strength)
layout(location = 3) in vec4 d; // second colour (shadow: softness), extra
out vec2 q; // in units: along p0->p1, across
flat out vec4 fb, fc, fd;
flat out vec3 ax; // direction, length
void main() {
    vec2 k = vec2(gl_VertexID & 1, gl_VertexID >> 1), v = a.zw - a.xy;
    float l = max(length(v), 1e-3), r = max(b.x, b.y);
    vec2 u = v / l;
    if (b.z < 0.5) r += d.x;
    else if (b.z < 2.5) r *= 1.25;
    else r *= 1.3;
    float len = b.z < 2.5 ? l : 0.0;
    q = vec2(mix(-r, len + r, k.x), mix(-r, r, k.y));
    fb = b; fc = c; fd = d; ax = vec3(u, l);
    vec2 p = (a.xy + u * q.x + vec2(-u.y, u.x) * q.y) / view;
    gl_Position = vec4(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
}
