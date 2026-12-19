in vec2 d;
flat in vec3 k;
out vec4 o;
void main() {
    float r = length(d) + 1e-3, u = (r - k.x) / k.y;
    float wave = cos((r - k.x) * 6.2832 / (26.0 + k.y * 0.28)) * exp(-u * u) * smoothstep(0.0, 14.0, r);
    o = vec4(d / r * wave * k.z * 1.5, 0.0, 0.0);
}
