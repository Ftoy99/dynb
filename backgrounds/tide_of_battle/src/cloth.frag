uniform sampler2D flags, burnt;
uniform float sunx;
uniform vec2 res;
flat in vec2 dim, spot;
flat in float phase, design, air, pole;
in vec2 uv;
in float slope;
in vec2 px;
out vec4 o;
vec4 staff(vec2 at) {
    float tip = 1.0 - smoothstep(0.03, 0.045, at.y);
    float w = mix(0.62, smoothstep(0.0, 0.03, at.y) * 0.95, tip);
    float b = N(vec2(at.x * 0.10, at.y * 0.9)).g - 0.5;
    vec3 c = mix(vec3(0.27, 0.14, 0.16), vec3(0.93, 0.62, 0.34), smoothstep(0.50, 0.56, at.x + b * 0.4));
    c = mix(c, vec3(1.0, 0.80, 0.40) * (0.8 + b), tip);
    float a = 1.0 - smoothstep(w - 0.25, w, abs(at.x - 0.5) * 2.0);
    return vec4(mix(c, vec3(0.74, 0.64, 0.74), air * 0.8) * a, a);
}
void main() {
    if (pole > 0.5) {
        o = staff(uv);
        return;
    }
    float haze = air * 0.75;
    vec2 part = vec2(mod(design, 2.0), floor(design / 2.0));
    vec2 u = clamp(uv, vec2(0.003), vec2(0.997));
    vec4 k = texture(flags, (part + u) / vec2(2.0, 4.0));
    k *= 1.0 - smoothstep(0.950, 0.958, uv.x); // strays of the next cell
    // folds in four flat tones; their borders lean and bend with the cloth and break up in dabs
    float fold = slope + 0.45 * sin(uv.y * 4.0 + uv.x * 5.0 + phase * 3.0) + (N(uv * vec2(0.7, 0.45) + phase).g - 0.5) * 1.1
        + (N(uv * vec2(1.6, 5.0) + phase * 2.0).g - 0.5) * 0.7;
    float level = (smoothstep(-0.86, -0.78, fold) + smoothstep(-0.14, -0.06, fold) + smoothstep(0.62, 0.70, fold)) - 1.5;
    float light = 1.0 + level * 0.20;
    vec3 c = k.rgb * light;
    // warm where a fold faces the sky, cool in the hollows
    c = mix(c, c * vec3(1.25, 1.08, 0.82) + vec3(0.10, 0.06, 0.0) * k.a, clamp(level * 0.45, 0.0, 1.0));
    c = mix(c, c * vec3(0.66, 0.74, 1.0), clamp(-level * 0.55, 0.0, 1.0));
    // light glowing through thin cloth toward the free end, on the temple side
    c += vec3(0.20, 0.11, 0.02) * uv.x * uv.x * k.a * (1.0 - haze);
    vec3 mist = mix(vec3(0.74, 0.64, 0.74), vec3(0.98, 0.78, 0.55), exp(-abs(px.x - sunx) / res.y * 2.0));
    float wide = dim.x / dim.y;
    // loose brown contours: in the hollow of a fold and round the hem, thick and thin
    float hand = N(uv * vec2(1.4, 0.9) + phase * 1.3).g;
    float ink = (1.0 - smoothstep(0.02, 0.10, abs(fold + 0.82))) * smoothstep(0.44, 0.56, hand) * smoothstep(0.05, 0.25, uv.x) * 0.55;
    float hem = min(min(uv.y, 1.0 - uv.y), uv.x * dim.x / dim.y);
    ink = max(ink, (1.0 - smoothstep(0.3, 1.0, hem / (0.006 + 0.020 * hand))) * 0.85);
    c = mix(c, vec3(0.23, 0.12, 0.12) * k.a, ink);
    // the fire's marks: burnt.frag
    vec4 b = texture(burnt, (spot + 0.5 + uv * (dim - 1.0)) / vec2(textureSize(burnt, 0)));
    float there = b.a * 4.0;
    b.a = (1.0 - b.a) / 0.75;
    // the raised paint of the cloth shows through
    float relief = dot(k.rgb, vec3(0.3, 0.5, 0.2)) / max(dot(textureLod(flags, (part + u) / vec2(2.0, 4.0), 5.0).rgb, vec3(0.3, 0.5, 0.2)), 0.05);
    c = mix(c, vec3(dot(c, vec3(0.3, 0.5, 0.2))) * vec3(1.02, 0.92, 0.84), 0.30 * uv.x * uv.x); // faded
    c = mix(c, b.rgb * k.a * light * clamp(relief, 0.65, 1.5), clamp(b.a, 0.0, 1.0));
    float a = smoothstep(0.25, 0.75, there);
    k.a *= a;
    c *= a;
    o = vec4(mix(c, mist * k.a, haze), k.a);
}
