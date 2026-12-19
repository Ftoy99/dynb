// each frame: glow of the sky, aurora, clouds; all other things are drawn over it. Linear light.
uniform sampler2D map;
uniform vec2 size, pole;
uniform float turn; // of the star map
uniform vec2 light; // night, sunset
uniform vec4 ribbon; // three clocks of the aurora, its strength
out vec4 o;
void main() {
    vec2 p = gl_FragCoord.xy / size.y;
    float night = light.x, k = cover(p);
    vec3 c = vec3(0.0);
    if (night > 0.0) {
        vec2 q = p - pole;
        vec3 m = textureLod(map, vec2((atan(q.y, q.x) - turn) / TAU, (length(q) - NEAR) / (FAR - NEAR)), 0.0).rgb;
        c = mix(vec3(0.010, 0.026, 0.085), vec3(0.0045, 0.011, 0.046), smoothstep(0.0, 1.0, p.y)) + m * m;
        if (ribbon.w > 0.0) {
            // a thin curtain, rays rising from its lower edge
            float x = p.x + 0.05 * sin(p.x * 4.0 + ribbon.y);
            float h = p.y - 0.60 - 0.22 * (p.x - 0.9) - 0.070 * sin(x * 2.3 + ribbon.x) - 0.030 * sin(x * 6.1 - ribbon.y);
            float ray = 0.35 + 1.1 * smoothstep(0.3, 0.75, textureLod(puff, vec2(x * 1.3 + 0.04 * sin(ribbon.z), 0.3), 0.0).g);
            float a = smoothstep(-0.018, 0.022, h) * exp(-max(h, 0.0) * 13.0 / ray) * (0.45 + 0.55 * ray);
            a *= smoothstep(0.10, 0.65, p.x) * smoothstep(1.75, 1.15, p.x);
            c += ribbon.w * a * mix(vec3(0.035, 0.30, 0.17), vec3(0.20, 0.07, 0.30), smoothstep(0.02, 0.16, h));
        }
        c = mix(c, vec3(0.030, 0.042, 0.080) * 1.3, k * 0.75) * night * night;
    }
    // by day only the clouds shine in the water; squared, as the water takes the root
    vec3 d = mix(vec3(0.21, 0.25, 0.26), mix(vec3(0.46, 0.19, 0.13), vec3(0.42, 0.28, 0.16), p.y), light.y) * k * (1.0 - night);
    o = vec4(c + d * d, 0.0);
}
