// Which windows are the Kvarts shell's own: they are cards that draw themselves, on glass of their own.
#pragma once
#include <window.h>

namespace KWin
{
inline bool ofShell(const Window *window)
{
    return window && window->resourceClass().endsWith(QLatin1String("quickshell"));
}
}
