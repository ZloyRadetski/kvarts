// Teaches KWin's own corner shader a second shape: corners cut at 45 degrees.
//
// KWin clips a window to its corners in the shaders it builds from base.frag and sdf.glsl (traits RoundedCorners and
// Border). KWin hands these programs out through ShaderManager::shader(); OpenGL gives their source back and links
// a program again in place. So: read the source of a program, put our function in front of KWin's, compile, link.
// No private symbol, no memory of KWin's is touched, and no code of this plugin is referred to afterwards.
//
// The changed shader draws every ordinary radius exactly as before. A cut is asked for per item, by radii no one
// else uses (see marked()): so cut and round windows can be on one screen, and switching is a change of radii only.
//
// Everything is tried on a program of our own first. A source that does not look as expected, or a uniform that
// would move, is a reason to leave KWin alone.
#pragma once

#include <epoxy/gl.h>

#include <opengl/glshader.h>
#include <opengl/glshadermanager.h>
#include <scene/borderradius.h>

#include <QByteArray>
#include <QList>
#include <QString>

#include <algorithm>
#include <cmath>

namespace KWin::cut
{

// ---- the radii that mean "cut" ---------------------------------------------------------------------------------
// Top left = bottom right = A, top right = bottom left = B, in pixels of the screen (KWin rounds radii to those):
//   A = whole pixels of the cut + 1,  B = A + 4 + eighths of a pixel of the cut
// Both are larger than the cut, so what KWin takes for hidden behind the window never includes a cut corner.

inline BorderRadius marked(qreal size, qreal scale)
{
    if (scale <= 0) {
        scale = 1;
    }
    const int eighths = std::lround(size * scale * 8);
    const int a = eighths / 8 + 1;
    const int b = a + 4 + eighths % 8;
    return BorderRadius(a / scale, b / scale, a / scale, b / scale);
}

inline bool isMarked(const BorderRadius &r)
{
    return r.topLeft() == r.bottomRight() && r.topRight() == r.bottomLeft() && r.topRight() > r.topLeft() + 1;
}

// ---- the shader ------------------------------------------------------------------------------------------------

inline constexpr char mark[] = "// kvarts: cut corners 1\n";

// toVector() gives top left, top right, bottom left, bottom right
inline constexpr char functions[] = R"(
bool kvartsIsCut(vec4 r) {
    return r.x == r.w && r.y == r.z && r.y - r.x > 1.5;
}
float kvartsCutBox(vec2 position, vec2 center, vec2 extents, vec4 r) {
    float size = r.x - 1.0 + clamp(r.y - r.x - 4.0, 0.0, 7.0) / 8.0;
    vec2 q = abs(position - center) - extents;
    return max(max(q.x, q.y), (q.x + q.y + size) * 0.70710678);
}
float sdfRoundedBox(vec2 position, vec2 center, vec2 extents, vec4 radius) {
    return kvartsIsCut(radius) ? kvartsCutBox(position, center, extents, radius)
                               : kwinRoundedBox(position, center, extents, radius);
}
)";

/// KWin's fragment source with our shape in it; empty when it is not the source we know
inline QByteArray changed(QByteArray source)
{
    const QByteArray head = "float sdfRoundedBox(vec2 position, vec2 center, vec2 extents, vec4 radius) {";
    const qsizetype at = source.indexOf(head);
    if (at < 0 || source.indexOf(head, at + 1) >= 0) {
        return QByteArray();
    }
    const qsizetype end = source.indexOf("\n}", at);
    if (end < 0) {
        return QByteArray();
    }
    // the outline: a slope moved out by the thickness, so the line is as thick there as on the sides
    const QByteArray outer = "float outer = sdfRoundedBox(position0, box.xy, box.zw + vec2(thickness), cornerRadius + vec4(thickness));";
    const qsizetype line = source.indexOf(outer);
    if (line < 0 || !source.contains("float inner = sdfRoundedBox(position0, box.xy, box.zw, cornerRadius);")) {
        return QByteArray();
    }
    source.insert(line + outer.size(), "\n    if (kvartsIsCut(cornerRadius)) { outer = inner - float(thickness); }");
    source.insert(end + 2, functions);
    source.replace(at, head.size(), QByteArray(head).replace("sdfRoundedBox", "kwinRoundedBox"));
    source.insert(at, mark);
    return source;
}

struct Uniform {
    QByteArray name;
    GLint location;
    GLenum type;
    GLint size;
    bool operator==(const Uniform &) const = default;
};

inline QList<Uniform> uniforms(GLuint program)
{
    GLint count = 0;
    glGetProgramiv(program, GL_ACTIVE_UNIFORMS, &count);
    QList<Uniform> list;
    for (GLint i = 0; i < count; i++) {
        char name[256] = {};
        GLint size = 0;
        GLenum type = 0;
        glGetActiveUniform(program, i, sizeof(name), nullptr, &size, &type, name);
        list << Uniform{name, glGetUniformLocation(program, name), type, size};
    }
    std::ranges::sort(list, {}, &Uniform::name);
    return list;
}

inline bool linked(GLuint program)
{
    glLinkProgram(program);
    GLint ok = 0;
    glGetProgramiv(program, GL_LINK_STATUS, &ok);
    return ok;
}

inline QByteArray sourceOf(GLuint shader)
{
    GLint length = 0;
    glGetShaderiv(shader, GL_SHADER_SOURCE_LENGTH, &length);
    QByteArray source(std::max(length, 1), 0);
    GLsizei got = 0;
    glGetShaderSource(shader, source.size(), &got, source.data());
    source.truncate(got);
    return source;
}

/// changes one of KWin's programs; the reason if it was left as it was
inline QString teachProgram(GLuint program)
{
    GLuint shaders[4] = {};
    GLsizei count = 0;
    glGetAttachedShaders(program, 4, &count, shaders);
    GLuint vertex = 0, fragment = 0;
    for (GLsizei i = 0; i < count; i++) {
        GLint type = 0;
        glGetShaderiv(shaders[i], GL_SHADER_TYPE, &type);
        (type == GL_FRAGMENT_SHADER ? fragment : vertex) = shaders[i];
    }
    if (count != 2 || !vertex || !fragment) {
        return QStringLiteral("a program is not made of two shaders");
    }
    const QByteArray original = sourceOf(fragment);
    if (original.contains(mark)) {
        return QString(); // by an earlier load of this effect
    }
    const QByteArray source = changed(original);
    if (source.isEmpty()) {
        return QStringLiteral("its corner shader is a different one");
    }

    const GLuint ours = glCreateShader(GL_FRAGMENT_SHADER);
    const char *text = source.constData();
    glShaderSource(ours, 1, &text, nullptr);
    glCompileShader(ours);
    GLint ok = 0;
    glGetShaderiv(ours, GL_COMPILE_STATUS, &ok);
    if (!ok) {
        char log[512] = {};
        glGetShaderInfoLog(ours, sizeof(log), nullptr, log);
        glDeleteShader(ours);
        return QStringLiteral("the changed shader does not compile: ") + QString::fromUtf8(log).simplified();
    }

    // a rehearsal: same inputs, same uniforms in the same places (KWin remembers where they are)
    const QList<Uniform> before = uniforms(program);
    const GLuint trial = glCreateProgram();
    glAttachShader(trial, vertex);
    glAttachShader(trial, ours);
    GLint attributes = 0;
    glGetProgramiv(program, GL_ACTIVE_ATTRIBUTES, &attributes);
    for (GLint i = 0; i < attributes; i++) {
        char name[256] = {};
        GLint size = 0;
        GLenum type = 0;
        glGetActiveAttrib(program, i, sizeof(name), nullptr, &size, &type, name);
        if (const GLint at = glGetAttribLocation(program, name); at >= 0) {
            glBindAttribLocation(trial, at, name);
            // KWin asked for these places already; asked again, they hold for the next link whatever the driver does
            glBindAttribLocation(program, at, name);
        }
    }
    const bool fits = linked(trial) && uniforms(trial) == before;
    QString why;
    if (!fits) {
        why = QStringLiteral("the changed shader does not fit into its program");
    } else {
        glDetachShader(program, fragment); // KWin's own lives on in no program: its source is kept above
        glAttachShader(program, ours);
        if (!linked(program) || uniforms(program) != before) {
            why = QStringLiteral("a program did not link again");
            glDetachShader(program, ours);
            const GLuint old = glCreateShader(GL_FRAGMENT_SHADER);
            const char *oldText = original.constData();
            glShaderSource(old, 1, &oldText, nullptr);
            glCompileShader(old);
            glAttachShader(program, old);
            linked(program);
            glDeleteShader(old);
        }
    }
    glDeleteProgram(trial);
    glDeleteShader(ours); // stays while a program uses it
    return why;
}

/// changes every corner program of the current context; the reason if one could not be. Not while one is in use.
inline QString teach()
{
    auto *manager = ShaderManager::instance();
    if (!manager) {
        return QStringLiteral("no shader manager");
    }
    if (manager->isShaderBound()) {
        return QStringLiteral("a shader is in use");
    }
    // every combination KWin's item renderer can ask for (saturation always comes with the colour space)
    QList<ShaderTraits> wanted{ShaderTrait::UniformColor | ShaderTrait::RoundedCorners};
    for (const ShaderTraits base : {ShaderTrait::MapTexture | ShaderTrait::RoundedCorners, ShaderTrait::MapExternalTexture | ShaderTrait::RoundedCorners, ShaderTraits(ShaderTrait::Border)}) {
        for (const ShaderTraits colour : {ShaderTraits(), ShaderTraits(ShaderTrait::TransformColorspace), ShaderTrait::TransformColorspace | ShaderTrait::AdjustSaturation}) {
            wanted << (base | colour) << (base | colour | ShaderTrait::Modulate);
        }
    }
    for (const ShaderTraits traits : std::as_const(wanted)) {
        GLint program = 0;
        if (!manager->pushShader(traits)) {
            continue; // KWin cannot draw with it either
        }
        glGetIntegerv(GL_CURRENT_PROGRAM, &program);
        manager->popShader();
        if (!program) {
            return QStringLiteral("a program is missing");
        }
        if (const QString why = teachProgram(program); !why.isEmpty()) {
            return why;
        }
    }
    return QString();
}

} // namespace KWin::cut
