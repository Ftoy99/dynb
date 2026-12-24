layout(location = 0) in vec4 pu; // x, y (y down), u, v
layout(location = 1) in vec4 col;
layout(location = 2) in vec4 mv; // drift x, y per second, life (0: still), phase
uniform vec2 dim; // size of the picture in units
uniform float t, flip;
out vec2 uv;
out vec4 c;
void main() {
    vec2 p = pu.xy;
    float a = 1.0;
    if (mv.z > 0.0) {
        // live, drift along the flow, fade out, start over
        float age = fract(t / mv.z + mv.w);
        p += mv.xy * (age - 0.5) * mv.z;
        a = smoothstep(0.0, 0.22, age) * (1.0 - smoothstep(0.75, 1.0, age));
        // the swell lifts what floats on it
        p.y += max(p.y - 0.62, 0.0) * 0.035 * sin(p.x * 4.0 + p.y * 14.0 - t * TAU * 1920.0 / 14400.0);
    }
    uv = pu.zw;
    c = vec4(col.rgb, col.a * a);
    gl_Position = vec4(p.x / dim.x * 2.0 - 1.0, (p.y / dim.y * 2.0 - 1.0) * flip, 0.0, 1.0);
}
