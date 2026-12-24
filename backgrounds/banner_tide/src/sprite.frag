// mode 0: a painted picture, 2: breathing light, 3: a ship's reflection, 4: oar, 5: smoke
uniform sampler2D pic;
uniform float t;
in vec2 uv;
flat in vec4 look, cell; // see sprite.vert
out vec4 o;
const vec3 AIR = vec3(0.74, 0.64, 0.74);
void main() {
    float mode = look.x, haze = look.z, power = look.w, line = cell.x;
    vec4 part = cell.w > 0.5 ? vec4(0, 0, 1, 1) : vec4(cell.yz, cell.yz + vec2(1.0 / 2.0, 1.0 / 3.0));
    if (mode < 0.5) {
        o = texture(pic, mix(part.xy, part.zw, uv));
        o.rgb = mix(o.rgb, AIR * o.a, haze);
    } else if (mode > 4.5) {
        float up = 1.0 - uv.y, cy = t / 14400.0;
        float n = N(vec2(uv.x * 0.30 - up * 0.10 + power, up * 0.22 - cy * 500.0)).r - 0.5;
        float m = 0.16 + 0.55 * up * up + 0.9 * n * up;
        float w = (uv.x - m) / (0.030 + 0.13 * up);
        float k = exp(-w * w) * smoothstep(0.0, 0.08, up) * (1.0 - smoothstep(0.35, 1.0, up)) * (1.0 - smoothstep(0.85, 1.0, uv.x));
        k *= 0.45 + 1.3 * N(vec2(uv.x * 0.7 - up * 0.4 + power, up * 0.5 - cy * 700.0)).b;
        o = vec4(mix(vec3(0.36, 0.28, 0.34), vec3(0.78, 0.60, 0.58), clamp(uv.x + n, 0.0, 1.0)), 1.0) * clamp(k * haze, 0.0, 0.6);
    } else if (mode > 3.5) {
        float d = abs(uv.x - 0.5) * 2.0, w = mix(0.34, 0.95, smoothstep(0.62, 0.72, uv.y));
        float a = (1.0 - smoothstep(w - 0.25, w, d)) * (1.0 - smoothstep(0.86, 1.0, uv.y));
        o = vec4(mix(vec3(0.25, 0.14, 0.15), vec3(0.66, 0.42, 0.28), smoothstep(0.3, 0.7, uv.x)) * a, a);
    } else if (mode < 2.5) {
        vec2 q = uv * 2.0 - 1.0;
        if (haze > 0.5) { // an ember: one short, ragged dab, turned its own way (cell.x)
            float a = cell.x * 6.0, n = N(uv * 0.05 + cell.x * 0.37).g;
            q = vec2(q.x * cos(a) + q.y * sin(a), (q.y * cos(a) - q.x * sin(a)) * 2.2);
            float k = (1.0 - smoothstep(0.55, 0.85, length(q) + (n - 0.5) * 1.4)) * min(power, 1.0) * 0.9;
            o = vec4(mix(vec3(0.72, 0.26, 0.12), vec3(0.96, 0.60, 0.26), smoothstep(-0.5, 0.6, q.x + n - 0.5)) * k, k);
            return;
        }
        float k = max(1.0 - dot(q, q), 0.0);
        k = min(k * k * power, 1.0);
        o = vec4(vec3(1.0, 0.72, 0.34) * k, 0.0);
    } else {
        float n = N(vec2(uv.x * 0.9 + t * 6.0 / 14400.0, uv.y * 0.8 - t * 60.0 / 14400.0)).g;
        vec2 q = clamp(vec2(uv.x + (n - 0.5) * 0.07 * (0.3 + uv.y), line - uv.y * 0.75 * line), 0.004, 0.996);
        o = textureLod(pic, mix(part.xy, part.zw, q), 2.0);
        o.rgb *= vec3(0.50, 0.58, 0.80);
        o *= smoothstep(0.38, 0.52, n + 0.16 - 0.25 * uv.y) * (1.0 - uv.y) * 0.75 * (1.0 - haze);
    }
}
