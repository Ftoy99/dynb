// the water surface: bent view of what is below, moving light, sky
uniform sampler2D scene, waves, water, noise, stars, winter;
uniform vec4 life; // night, snow, autumn, spring
uniform float gold;
uniform float clock;
uniform vec2 view;
uniform vec4 drift;
uniform vec4 drift2;
uniform vec3 sun;
uniform vec3 tint;
in vec2 uv;
in vec2 p;
out vec4 o;

void main() {
    vec2 g = texture(waves, uv).xy;
    // depth behind the rim, snow, light, cracks and frost (ice.frag)
    vec4 cold = life.y > 0.0 ? texture(winter, uv) : vec4(-1e3, 0.0, 0.0, 0.0);
    float ice = cold.x, hard = smoothstep(0.0, 2.5, ice);
    // still water under the ice
    g *= 1.0 - 0.75 * smoothstep(-10.0, 60.0, ice);
    vec4 below = texture(scene, uv + vec2(g.x, -g.y) * 30.0 / view);
    // at night the water is a mirror; only the koi (alpha) keep their light
    vec3 c = below.rgb * mix(1.0, mix(0.20, 1.75, below.a), life.x * (1.0 - 0.5 * hard));
    vec2 q = p + g * 110.0;
    // light through the waves, in slow drifting pools between the trees
    float pool = mix(0.40, 1.0, smoothstep(0.0, 1.0, texture(noise, q / 5600.0 + drift2.xy).r));
    vec2 w1 = texture(water, q / 1500.0 + drift.xy).rg, w2 = texture(water, q.yx / 1130.0 + drift.zw).rg;
    float net = w1.r * w1.r * 0.62 + w2.r * w2.r * 0.38;
    float ca = net * net * 2.9 + w1.g * w2.g * 0.6;
    ca *= 1.0 - 0.85 * life.x;
    c *= tint * (0.78 + 0.34 * pool + ca * (0.22 + 0.95 * pool));
    c += vec3(0.040, 0.052, 0.034) * ca * pool;
    // sky between leaves, mirrored
    float sky = smoothstep(0.50, 0.98, texture(noise, (p + g * 620.0) / 3300.0 + drift2.zw).g);
    c += mix(vec3(0.50, 0.66, 0.70) * (1.0 - 0.85 * life.x), vec3(1.0, 0.50, 0.30) * 1.5, gold * 0.8) * sky * 0.06;
    c += vec3(0.26, 0.10, 0.05) * gold * (0.35 + 0.65 * uv.y);
    // a breeze leaves the mirror whole, rings and the long wave tear it
    vec2 tear = vec2(g.x, -g.y) * mix(0.35, 1.2, smoothstep(0.03, 0.12, length(g)));
    vec4 high = sky_reflection(stars, uv, tear);
    c *= 1.0 - 0.55 * high.a * (1.0 - hard);
    c += sqrt(high.rgb) * (1.0 - 0.7 * below.a) * (1.0 - 0.9 * hard);
    vec3 n = normalize(vec3(-g * 1.15, 1.0));
    float s = max(dot(n, normalize(sun + vec3(0.0, 0.0, 1.35))), 0.0);
    c += vec3(0.95, 0.97, 0.88) * (smoothstep(0.955, 1.0, s) * 0.10 + pow(s, 90.0) * 0.16) * (0.35 + 0.65 * pool) * (1.0 - 0.85 * life.x);
    c += dot(g, sun.xy) * vec3(0.10, 0.13, 0.13) * (1.0 - 0.5 * life.x);

    // thin clear ice grows in from the edges, snow lies on the old part of it
    if (life.y > 0.0) {
        vec3 sheet = mix(c, vec3(0.55, 0.72, 0.78) * tint, 0.27);
        sheet += tint * (cold.w + 0.10 * smoothstep(26.0, 0.0, ice) + 0.34 * smoothstep(4.5, 1.5, abs(ice - 2.5)));
        sheet *= 1.0 - 0.30 * cold.z * (1.0 - cold.y);
        sheet = mix(sheet, mix(vec3(0.66, 0.77, 0.90), vec3(0.90, 0.94, 0.97), cold.z) * tint, cold.y * 0.96);
        c = mix(c * (1.0 - 0.30 * smoothstep(-22.0, 0.0, ice)), sheet, hard);
    }
    vec2 v = uv - 0.5;
    c *= 1.0 - 0.55 * dot(v, v);
    // hide 8-bit steps in the dark gradients
    float d = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715))));
    o = vec4(c + (d - 0.5) / 255.0, 1.0);
}
