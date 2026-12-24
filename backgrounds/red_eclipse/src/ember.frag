in float a;
in float hot;
out vec4 o;
void main() {
    float d = length(gl_PointCoord - 0.5) * 2.0;
    float k = (1.0 - smoothstep(0.2, 1.0, d)) * a;
    o = vec4(mix(vec3(1.0, 0.28, 0.18), vec3(1.0, 0.85, 0.70), clamp(hot, 0.0, 1.0)) * k, k * 0.6);
}
