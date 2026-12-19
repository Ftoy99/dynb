uniform vec2 view;
out vec2 uv;
out vec2 p; // pond units, y down
void main() {
    uv = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2.0;
    p = vec2(uv.x, 1.0 - uv.y) * view;
    gl_Position = vec4(uv * 2.0 - 1.0, 0.0, 1.0);
}
