// All banners: 6 vertices for the pole, then a grid hung on it, waves running out to the free end.
// b, per banner: top of the cloth at the pole and its size (px); phase, whole cycles per wrap of
// t, design, haze; width and foot of the pole (px), place in the picture of burns
uniform vec2 res;
uniform vec4 b[66];
uniform float t, amp;
flat out vec2 dim, spot;
flat out float phase, design, air, pole;
out vec2 uv;
out float slope;
out vec2 px;
const int NX = 48, NY = 10;
void main() {
    int i = gl_VertexID / 2886 * 3, n = gl_VertexID % 2886;
    vec2 pos = b[i].xy;
    dim = b[i].zw;
    phase = b[i + 1].x;
    float rate = b[i + 1].y;
    design = b[i + 1].z;
    air = b[i + 1].w;
    spot = b[i + 2].zw;
    pole = float(n < 6);
    if (n < 6) {
        uv = vec2(n == 1 || n >= 4, n == 2 || n == 3 || n == 5);
        px = vec2(pos.x + (uv.x - 0.5) * b[i + 2].x, mix(pos.y - dim.y * 0.22, b[i + 2].y, uv.y));
        slope = 0.0;
        gl_Position = vec4(px.x / res.x * 2.0 - 1.0, 1.0 - px.y / res.y * 2.0, 0.0, 1.0);
        return;
    }
    int q = (n - 6) / 6, k = n % 6;
    ivec2 c = ivec2(q % NX, q / NX) + ivec2(k == 1 || k == 2 || k == 4, k == 2 || k == 4 || k == 5);
    vec2 u = vec2(c) / vec2(NX, NY);
    float w = t * 6.2831853 * rate / 14400.0;
    float a1 = u.x * 8.5 - w + phase + u.y * 1.3;
    float a2 = u.x * 17.0 - w * 2.0 + phase * 2.3 - u.y * 3.1;
    float grow = u.x * (0.35 + 0.65 * u.x);
    float wave = sin(a1) + 0.35 * sin(a2);
    vec2 p = u * dim;
    p.y += grow * dim.y * amp * wave;
    p.y += u.x * u.x * dim.y * (0.20 - amp * 0.7);           // sag, lifted by the wind
    p.y *= 1.0 - 0.10 * u.x;
    p.x -= grow * dim.x * amp * 0.20 * (1.0 + cos(a1 * 1.0));  // the folds eat length
    p.x += (u.y - 0.5) * u.x * dim.y * 0.10 * sin(a1 * 0.5 + 1.0);
    slope = (cos(a1) + 0.6 * cos(a2)) * min(u.x * 3.0, 1.0);
    uv = u;
    p += pos;
    px = p;
    gl_Position = vec4(p.x / res.x * 2.0 - 1.0, 1.0 - p.y / res.y * 2.0, 0.0, 1.0);
}
