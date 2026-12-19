uniform sampler2D a, b;
uniform float mixf;
in vec2 uv;
in float glow;
out vec4 o;
void main() {
    o = vec4(mix(texture(a, uv).rgb, texture(b, uv).rgb, mixf) * (1.0 + glow), 1.0);
}
