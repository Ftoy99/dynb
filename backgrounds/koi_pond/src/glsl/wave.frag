// slope of the water: two crossing breezes (rings are added on top)
uniform sampler2D water;
uniform vec4 drift;
uniform float breeze;
uniform vec4 swell;
in vec2 p;
out vec4 o;
void main() {
    vec2 a = texture(water, p / 1900.0 + drift.xy).ba - 0.5;
    vec2 b = texture(water, p.yx / 1130.0 + drift.zw).ab - 0.5;
    // the long slow wave
    float u = (dot(p, swell.xy) + 60.0 * (a.x + b.y) - swell.z) / 420.0;
    vec2 big = swell.xy * sin(u * 5.0) * exp(-u * u) * swell.w * 0.34;
    o = vec4((a * 0.62 + b * 0.38) * breeze + big, 0.0, 1.0);
}
