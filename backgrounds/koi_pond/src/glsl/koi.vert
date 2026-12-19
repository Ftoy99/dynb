uniform vec2 view;
uniform vec3 shade; // x, y: shadow offset per unit of height; z: 1 = draw the shadow
uniform vec4 fish[28];
uniform float pixel;
layout(location = 0) in vec4 a; // x, y, along 0..1, across (body lengths)
layout(location = 1) in vec3 b; // direction of the back, index
out vec2 q;
out vec2 dir;
flat out vec4 f0; // kind, seed x, seed y, length
flat out vec4 f1; // depth, fin left, fin right, beat
flat out float px; // pixel size in body lengths
void main() {
    int i = int(b.z + 0.5) * 2;
    f0 = fish[i]; f1 = fish[i + 1];
    q = a.zw;
    dir = b.xy;
    px = pixel / f0.w;
    vec2 p = (a.xy + shade.xy * (18.0 + 92.0 * (1.0 - f1.x)) * shade.z) / view;
    gl_Position = vec4(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
}
