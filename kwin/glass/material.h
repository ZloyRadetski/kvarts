// What a plate of glass is made of, as kvarts-configd writes it into $KVARTS_RUNTIME_DIR/glass.json (the format is in the
// head of kvarts-glass.cpp). Read by kvarts-glass.cpp (the plates of the shell) and kwin/motion/kvarts-jelly.cpp (a window
// while it is dragged or resized), so both take the same from the look.
#pragma once

#include <QColor>
#include <QJsonDocument>
#include <QJsonObject>
#include <QStandardPaths>
#include <QString>

#include <algorithm>
#include <cmath>

namespace KWin::liquid
{
struct Material {
    bool glass = false;     // false: the shell draws it by itself
    bool liquid = false;    // and not frosted
    float blur = 0.5, refraction = 0, edge = 16, dim = 0, saturation = 1, rim = 0, opacity = 0, shadow = 0, spill = 0, depth = 0, flip = 0;
    QColor tint = Qt::white;
};

/// a number of the file, within its bounds
inline float number(const QJsonObject &o, const char *key, float fallback, float min, float max)
{
    const double v = o.value(QLatin1String(key)).toDouble(fallback);
    return std::isfinite(v) ? std::clamp(float(v), min, max) : fallback;
}

/// one entry of `materials`, or `dragged`
inline Material material(const QJsonObject &m)
{
    const QString kind = m.value(QLatin1String("kind")).toString();
    Material out;
    out.glass = kind == QLatin1String("glass") || kind == QLatin1String("frosted");
    out.blur = number(m, "blur", 0.5, 0, 1);
    out.dim = number(m, "dim", 0, 0, 1);
    out.saturation = number(m, "saturation", 1, 0, 2);
    out.opacity = number(m, "opacity", 0, 0, 1);
    if (kind == QLatin1String("glass")) {
        out.liquid = true;
        out.refraction = number(m, "refraction", 0.5, 0, 1);
        out.edge = number(m, "edge", 16, 0, 64);
        out.rim = number(m, "rim", 0.5, 0, 1);
        out.shadow = number(m, "shadow", 0, 0, 1);
        out.spill = number(m, "spill", 0, 0, 1);
        out.depth = number(m, "depth", 0, 0, 1);
        out.flip = number(m, "flip", 0, 0, 1);
    }
    const QString tint = m.value(QLatin1String("tint")).toString();
    if (tint.size() == 7 && tint.startsWith(QLatin1Char('#')) && QColor::isValidColorName(tint)) {
        out.tint = QColor::fromString(tint);
    }
    return out;
}

/// where the files of the session are
inline QString runtimeDir()
{
    const QString own = qEnvironmentVariable("KVARTS_RUNTIME_DIR");
    return own.isEmpty() ? QStandardPaths::writableLocation(QStandardPaths::RuntimeLocation) + QStringLiteral("/kvarts") : own;
}
}
