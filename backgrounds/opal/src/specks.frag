in float alpha;
in float warm;
out vec4 o;
void main() {
    float a = alpha * (1.0 - smoothstep(0.55, 1.0, length(gl_PointCoord * 2.0 - 1.0)));
    o = vec4(mix(vec3(1.0), vec3(1.0, 0.97, 0.82), warm) * a, a);
}
