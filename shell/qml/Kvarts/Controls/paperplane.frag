#version 440
// The old wallpaper folded into a paper plane, over the new one (PaperPlane.qml, which works out where each piece of paper is).
// The colour of the back of the sheet is part of the drawn effect, not of the interface, so it does not come from the theme.
//   /usr/lib/qt6/bin/qsb --glsl "100 es,120,150" --hlsl 50 --msl 12 -o paperplane.frag.qsb paperplane.frag
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float progress;
    float ratio;    // the long side of the screen by the short one
    float tall;     // 1: the screen stands upright, the plane flies up
    float mirror;   // -1: the other way (upright: leaning to the other side)
    vec2 size;
    vec4 shade;     // the shadow: offset, softness, darkness
    // a piece each: the 3x3 part takes a ray from the eye to (u, v, 1) on the sheet, u from the nose and v from the middle
    // line; the last column is cos and sin of its first crease and its last one, the last row is light, side, front
    mat4 f0;
    mat4 f1;
    mat4 f2;
    mat4 f3;
    mat4 f4;
    mat4 f5;
    mat4 f6;
    mat4 f7;
};
layout(binding = 1) uniform sampler2D oldPic;
layout(binding = 2) uniform sampler2D newPic;

const float EYE = 2.6;      // as in PaperPlane.qml

// the two nearest pieces under this pixel: the nearer one is blended over the other at its edge
float t1 = 1e6, t2 = 1e6;       // how far
float c1 = 0.0, c2 = 0.0;       // how much of the pixel
vec2 at1 = vec2(0.0), at2 = vec2(0.0);      // where on the sheet, v with its side
vec2 look1 = vec2(1.0), look2 = vec2(1.0);  // light, front
float cover = 0.0;
float dark = 0.0;

// the distance inwards from the edge of the piece
float inside(mat4 m, vec2 q)
{
    float crease = min(m[3][0] * q.y - m[3][1] * q.x, m[3][3] * q.x - m[3][2] * q.y);
    // (the last one: a narrow piece with soft creases would run out in front of the nose)
    return min(min(crease, q.x), min(ratio - q.x, 0.5 - q.y));
}
void piece(mat4 m, vec3 ray, vec3 low)
{
    vec3 h = (m * vec4(ray, 0.0)).xyz;
    float z = h.z < -1e-4 ? h.z : -1e-4;
    vec2 q = -h.xy / z;
    float px = clamp(max(length(dFdx(q)), length(dFdy(q))), 1e-5, 0.01);
    float c = h.z < -1e-4 ? clamp(inside(m, q) / px + 1.0, 0.0, 1.0) : 0.0;
    float t = -1.0 / z;
    vec2 at = vec2(q.x, q.y * m[1][3]);
    vec2 look = vec2(m[0][3], m[2][3]);
    cover = max(cover, c);
    if (c > 0.0 && t < t1) {
        t2 = t1; c2 = c1; at2 = at1; look2 = look1;
        t1 = t; c1 = c; at1 = at; look1 = look;
    } else if (c > 0.0 && t < t2) {
        t2 = t; c2 = c; at2 = at; look2 = look;
    }
    // the same piece, seen from where its shadow falls
    h = (m * vec4(low, 0.0)).xyz;
    if (h.z < -1e-4)
        dark = max(dark, smoothstep(-shade.z, 0.3 * shade.z, inside(m, -h.xy / h.z)));
}

vec4 sheet(vec2 at)
{
    vec2 p = vec2(0.5 * ratio - at.x, at.y);
    p = tall > 0.5 ? vec2(p.y * mirror, -p.x) : vec2(p.x * mirror, p.y);
    return texture(oldPic, p * min(size.x, size.y) / size + 0.5);
}
vec4 paper(vec2 at, vec2 look, float px)
{
    // the plane is much smaller than the picture on it: four places in the pixel instead of one
    vec2 o = vec2(0.25, 0.1) * px, r = vec2(-o.y, o.x);
    vec4 c = 0.25 * (sheet(at + o) + sheet(at - o) + sheet(at + r) + sheet(at - r));
    if (look.y < 0.5)
        c.rgb = mix(vec3(0.95, 0.94, 0.91), c.rgb, 0.14);       // the back: white, the print shows through a little
    c.rgb = clamp(c.rgb * look.x, 0.0, 1.0);
    return c;
}

void main()
{
    vec2 uv = qt_TexCoord0;
    vec4 c = texture(newPic, uv);
    if (progress <= 0.0) {
        c = texture(oldPic, uv);
    } else if (progress < 1.0) {
        vec2 p = (uv - 0.5) * size / min(size.x, size.y);
        vec2 s = p - shade.xy;
        p = tall > 0.5 ? vec2(-p.y, p.x) : p;
        s = tall > 0.5 ? vec2(-s.y, s.x) : s;
        // upright it is only the drift to a side that changes, the way is always up
        vec2 way = tall > 0.5 ? vec2(1.0, mirror) : vec2(mirror, 1.0);
        p *= way;
        s *= way;
        vec3 ray = vec3(p, -EYE), low = vec3(s, -EYE);
        piece(f0, ray, low);
        piece(f1, ray, low);
        piece(f2, ray, low);
        piece(f3, ray, low);
        piece(f4, ray, low);
        piece(f5, ray, low);
        piece(f6, ray, low);
        piece(f7, ray, low);
        c.rgb *= 1.0 - shade.w * dark;
        if (cover > 0.0) {
            float px = 2.5 / min(size.x, size.y);
            if (c2 > 0.0 && c1 < 1.0)
                c = mix(c, paper(at2, look2, px), c2);
            c = mix(c, paper(at1, look1, px), c1);
        }
    }
    fragColor = c * qt_Opacity;
}
