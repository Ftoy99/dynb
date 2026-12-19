precision highp int;
const float TAU = 6.2831853, NEAR = 0.8, FAR = 2.5; // the star map is a ring around the pole, 1 = screen height
vec3 hash3(vec2 p) {
    vec3 q = fract(vec3(p.xyx) * vec3(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.xxy + q.yzz) * q.zyx);
}
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash3(i).x, hash3(i + vec2(1, 0)).x, f.x), mix(hash3(i + vec2(0, 1)).x, hash3(i + vec2(1, 1)).x, f.x), f.y);
}
float fbm(vec2 p) {
    float v = 0.0, a = 0.5;
    for (int i = 0; i < 6; i++) { v += a * noise(p); p = mat2(0.8, 0.6, -0.6, 0.8) * p * 2.03 + 17.1; a *= 0.5; }
    return v;
}
