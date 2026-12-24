// the soft parts, at half the screen size: the halo's rays and the nebula behind the hole.
// The dust is not one of them: its streaks are a pixel thin and step when drawn smaller.
uniform sampler2D lensTex, noise;
uniform vec2 size; // of the screen
uniform float t;
uniform float roll;
layout(location = 0) out vec4 rays_out; // the halo's rays
layout(location = 1) out vec4 sky_out;

// a far cloud behind the hole: its filaments are drawn out into arcs around it
vec3 nebula(vec2 p, float b, float ang) {
    vec2 d = vec2(t * 8.0 / WRAP, 0.0);
    float body = textureLod(noise, p * 0.33 + d, 1.0).r;
    body = smoothstep(0.35, 0.95, body) * smoothstep(0.25, 0.8, textureLod(noise, p * 0.8 - d + 0.5, 1.0).b);
    // long thin arcs round the hole, the far cloud drawn out by its pull
    float a = ang / TAU;
    float w = textureLod(noise, p * 0.7, 2.0).a;
    float arc = textureLod(noise, vec2(a + t * 8.0 / WRAP, b * 5.0 + w * 0.25), 1.0).g;
    arc = smoothstep(0.60, 0.90, arc) * smoothstep(0.25, 0.45, b) * (1.0 - smoothstep(0.55, 1.0, b));
    vec3 hue = mix(vec3(0.015, 0.11, 0.15), vec3(0.08, 0.04, 0.17), smoothstep(0.35, 0.65, w));
    return hue * body * 0.40 + (hue * 0.6 + vec3(0.012, 0.045, 0.07)) * arc * (0.25 + body) * 0.8;
}

void main() {
    ivec2 ip = ivec2(gl_FragCoord.xy);
    vec2 at = gl_FragCoord.xy * 2.0;
    vec2 off = texelFetch(lensTex, ip, 0).rg;
    vec2 q = (at - size * CENTRE) / unit(size);
    float cr = cos(roll), sr = sin(roll);
    vec2 u = mat2(cr, -sr, sr, cr) * q;
    float b = length(q);
    float ang = atan(u.y, u.x);
    vec2 ca = vec2(ang / TAU, 0.0);
    float ray = textureLod(noise, ca * 6.0 + vec2(t * 24.0 / WRAP, 0.13), 1.0).a
              * textureLod(noise, ca * 11.0 - vec2(t * 40.0 / WRAP, -0.61), 1.0).r;
    rays_out = vec4(ray);
    sky_out = vec4(off.x < 50.0 ? nebula(q + off, b, ang) : vec3(0.0), 1.0);
}
