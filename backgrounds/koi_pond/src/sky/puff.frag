// baked once: tiling soft noise for clouds (r) and finer wisps (g)
uniform vec2 size;
out vec4 o;
float tiled(vec2 p, float n) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    vec4 h = vec4(hash3(mod(i, n)).x, hash3(mod(i + vec2(1, 0), n)).x, hash3(mod(i + vec2(0, 1), n)).x, hash3(mod(i + 1.0, n)).x);
    return mix(mix(h.x, h.y, f.x), mix(h.z, h.w, f.x), f.y);
}
float sum(vec2 uv, float n) {
    float v = 0.0, a = 0.5;
    for (int i = 0; i < 5; i++) { v += a * tiled(uv * n, n); n *= 2.0; a *= 0.5; }
    return v / 0.97;
}
void main() {
    vec2 uv = gl_FragCoord.xy / size;
    o = vec4(sum(uv, 4.0), sum(uv, 9.0), 0.0, 1.0);
}
