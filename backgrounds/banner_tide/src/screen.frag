uniform sampler2D pic; // row 0 = top
uniform vec2 res;
out vec4 o;
void main() { o = texture(pic, vec2(gl_FragCoord.x / res.x, 1.0 - gl_FragCoord.y / res.y)); }
