layout(location = 0) in vec2 pos;
layout(location = 1) in vec4 uvlk;
layout(location = 2) in vec4 col;
uniform vec2 u_size;
out vec2 v_uv, v_pos;
flat out vec2 v_lk;
out vec4 v_col;
void main() {
    v_uv = uvlk.xy;
    v_lk = uvlk.zw;
    v_col = col;
    v_pos = pos;
    // the middle of the world is the middle of the screen
    vec2 p = (pos - vec2(1280.0, 720.0)) / u_size + 0.5;
    gl_Position = vec4(p.x * 2.0 - 1.0, 1.0 - p.y * 2.0, 0.0, 1.0);
}
