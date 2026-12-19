// The moving sky of sky.rs mirrored in the water.
//   uv     screen position 0..1, y up
//   slope  tilt of the surface, 0 = flat; 0.05..0.2 = ripples that stretch and tear it
// Returns LINEAR light to add; a = how much birds darken the water.
vec4 sky_reflection(sampler2D sky, vec2 uv, vec2 slope) {
    float l = length(slope);
    vec2 d = slope * (l / (l + 0.03)) * 0.5 * vec2(0.5625, 1.0);
    // two parts of the sky per pixel: the same one when calm, drifting apart when rough
    return 0.5 * (texture(sky, uv + d) + texture(sky, uv + d * 0.7)) / (1.0 + 1.5 * l * l);
}
