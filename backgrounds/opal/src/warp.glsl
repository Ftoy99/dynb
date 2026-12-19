// slow liquid bend shared by the marble and the specks, at most ~0.035
vec2 warp(vec2 p, float t) {
    return 0.013 * vec2(
        sin(p.y * 5.1 + t * 0.21) + sin(p.y * 2.3 - t * 0.13 + p.x * 3.0) + 0.6 * sin(p.x * 7.0 + t * 0.17),
        sin(p.x * 4.3 - t * 0.19) + sin(p.x * 2.9 + t * 0.11 + p.y * 3.7) + 0.6 * sin(p.y * 8.0 - t * 0.23));
}
