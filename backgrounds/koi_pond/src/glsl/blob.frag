// round shadow of a pad on the floor
in vec2 q;
flat in vec4 f;
out vec4 o;
void main() {
    o = vec4(0.0, 0.012, 0.018, 1.0) * smoothstep(1.25, 0.62, length(q)) * 0.50 * (1.0 - f.z) * smoothstep(0.0, 0.5, f.w);
}
