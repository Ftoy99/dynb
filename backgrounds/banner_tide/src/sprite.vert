// All small pictures and lights of a frame, 6 vertices each, 3 vec4 in q:
// rect in px, y down (x0, y0, x1, y1); mode, tilt, haze, power; x = lean of an oar, waterline of
// the picture or turn of an ember, yz = corner of the picture's cell, w = 1: the whole picture is meant
uniform vec2 res;
uniform vec4 q[192];
out vec2 uv;
flat out vec4 look, cell;
void main() {
    int i = gl_VertexID / 6 * 3, k = gl_VertexID % 6;
    vec4 rect = q[i];
    look = q[i + 1];
    cell = q[i + 2];
    uv = vec2(k == 1 || k >= 4, k == 2 || k == 3 || k == 5);
    vec2 p = mix(rect.xy, rect.zw, uv);
    p.y += (uv.x - 0.5) * look.y;
    if (look.x == 4.0) p.x += uv.y * cell.x;
    gl_Position = vec4(p.x / res.x * 2.0 - 1.0, 1.0 - p.y / res.y * 2.0, 0.0, 1.0);
}
