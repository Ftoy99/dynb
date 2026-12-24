uniform float t, wide, px; // px = screen height in pixels
uniform vec3 sun;
out float a;
out float hot;
float hash(float n) { return fract(sin(n * 78.233) * 43758.5453); }
void main() {
    float i = float(gl_VertexID);
    float k = hash(i + 0.5), k2 = hash(i + 7.7), k3 = hash(i + 31.1);
    float life = k < 0.33 ? 9.6 : k < 0.66 ? 14.4 : 20.0; // all divide the 4 h wrap
    float age = fract(t / life + k2);
    float gone = age * life;
    vec2 p;
    float size;
    if (gl_VertexID < 130) { // thrown off the bright side
        float th = 3.02 + (k3 - 0.5) * (hash(i + 3.0) < 0.75 ? 1.5 : 4.5);
        vec2 n = vec2(cos(th), -sin(th));
        float go = gone * (0.004 + 0.008 * hash(i + 9.0));
        p = sun.xy + n * (sun.z * 1.005 + go) + vec2(0.0, -0.0012 * gone) + 0.006 * sin(vec2(gone * 0.9 + i, gone * 0.7 + 2.0 * i));
        size = (0.0016 + 0.0050 * pow(k3, 3.0)) * (1.0 - 0.6 * age);
        hot = 1.0 - age * 1.6;
    } else { // rising from the land
        p = vec2(k3 * wide, 1.02 - gone * (0.008 + 0.012 * hash(i + 5.0)));
        p.x += 0.02 * sin(gone * 0.45 + i) + gone * 0.002;
        size = 0.0018 + 0.0030 * pow(k, 4.0);
        hot = 0.15;
    }
    a = smoothstep(0.0, 0.1, age) * (1.0 - smoothstep(0.5, 1.0, age)) * (0.75 + 0.25 * sin(gone * 2.2 + i));
    gl_PointSize = max(size * px * 2.0, 2.0);
    gl_Position = vec4(p.x / wide * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
}
