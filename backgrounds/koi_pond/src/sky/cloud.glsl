uniform sampler2D puff;
uniform vec4 wind; // how far the two layers have drifted, in tiles
uniform float cloudy; // 0 clear .. 1 many
// thin clouds over p (1 = screen height), 0..1
float cover(vec2 p) {
    float a = textureLod(puff, p * vec2(0.42, 0.62) + wind.xy, 0.0).r, b = textureLod(puff, p * vec2(0.83, 1.1) + wind.zw, 0.0).g;
    return smoothstep(0.60, 0.92, a * 0.72 + b * 0.36 + 0.17 * cloudy);
}
