// baked once per size: where a pixel lies along the river of wreckage (s) and across it (x, in widths)
uniform vec2 size; // of the screen; this is drawn at half of it
out vec4 frag;

void main() {
    vec2 q = (gl_FragCoord.xy * 2.0 - size * CENTRE) / unit(size);
    float best = 1e3, s = 0.0, side = 0.0;
    vec2 a = path(0.0);
    float sa = 0.0;
    for (int i = 1; i <= 20; i++) {
        float sb = float(i) * 0.08;
        vec2 bb = path(sb), ab = bb - a, ap = q - a;
        float h = clamp(dot(ap, ab) / dot(ab, ab), 0.0, 1.0);
        vec2 off = ap - ab * h;
        float d2 = dot(off, off);
        if (d2 < best) {
            best = d2;
            s = mix(sa, sb, h);
            side = sign(ab.x * ap.y - ab.y * ap.x);
        }
        a = bb;
        sa = sb;
    }
    frag = vec4(s, sqrt(best) * side / (width(s) * 1.15), 0.0, 1.0);
}
