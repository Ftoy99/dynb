flat in vec4 f;
flat in float box;
out vec4 o;
void main() {
    vec2 d = (gl_PointCoord - 0.5) * box / f.w;
    float r = dot(d, d);
    o = vec4(f.rgb * (exp(-r) + 0.03 * exp(-sqrt(r) / 1.5)) * smoothstep(9.0, 6.0, r), 0.0);
}
