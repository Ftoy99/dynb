uniform float t;
uniform ivec2 grid;
out vec2 uv;
out float glow;
void main() {
    int q = gl_VertexID / 6, k = gl_VertexID % 6;
    ivec2 c = ivec2(q % grid.x, q / grid.x) + ivec2(k == 1 || k == 2 || k == 4, k == 2 || k == 4 || k == 5);
    vec2 p = vec2(c) / vec2(grid);
    uv = 0.5 + (p - 0.5) * 0.92 + warp(p, t);
    glow = 0.035 * sin(p.x * 3.0 + p.y * 2.0 - t * 0.35);
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
