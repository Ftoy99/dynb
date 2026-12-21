uniform sampler2DArray u_day, u_dark;
in vec2 v_uv, v_pos;
flat in vec2 v_lk;
in vec4 v_col;
out vec4 o;
void main() {
    int kind = int(v_lk.y + 0.5);
    // colours come in straight, everything leaves premultiplied
    vec4 tint = vec4(v_col.rgb * v_col.a, v_col.a);
    if (kind == 0) {
        vec3 uv = vec3(v_uv / vec2(textureSize(u_day, 0).xy), v_lk.x);
        // most of the day only one of the two pictures shows
        vec4 c = u_night <= 0.0 ? texture(u_day, uv) : u_night >= 1.0 ? texture(u_dark, uv) : mix(texture(u_day, uv), texture(u_dark, uv), u_night);
        // warm light while the sun is low
        float low = u_night * (1.0 - u_night) * 4.0;
        c.rgb *= mix(vec3(1.0), vec3(1.12, 0.92, 0.88), low);
        o = c * tint;
    } else if (kind == 1) {
        float d = max(0.0, 1.0 - length(v_uv));
        o = vec4(tint.rgb * d * d, 0.0);
    } else if (kind == 2) {
        o = tint * smoothstep(0.0, fwidth(v_uv.y) * 1.5, 1.0 - abs(v_uv.y));
        o.rgb *= mix(vec3(1.0), vec3(0.42, 0.42, 0.78), u_night);
    } else if (kind == 3) {
        o = river(v_uv, v_pos) * tint;
    } else if (kind == 4) {
        o = fall(v_uv, v_col.a);
    } else if (kind == 6) {
        o = orb(v_uv) * tint;
    } else {
        o = vec4(sky(v_uv), 1.0);
    }
}
