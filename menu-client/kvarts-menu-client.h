// What every module that hands a program's menus to the Kvarts shell shares (gtk/module4, qt/menu): the way to
// kvarts-wmd and the limits. The protocol: MenuCommand and MenuEvent in crates/kvarts-proto, one JSON object per line.
#pragma once
#include <errno.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <unistd.h>

enum {
    KVARTS_MENU_MAX_ROWS = 512,
    KVARTS_MENU_MAX_DEPTH = 6,
    KVARTS_MENU_MAX_LINE = 60000,
    KVARTS_MENU_PATIENCE = 250,     // ms; when the menu is not on the screen by then, the program shows its own
};

/// one connection per menu, not blocking; -1: nobody there
static inline int kvarts_menu_connect(void)
{
    struct sockaddr_un at;
    memset(&at, 0, sizeof at);
    at.sun_family = AF_UNIX;
    const char *own = getenv("KVARTS_RUNTIME_DIR"), *run = getenv("XDG_RUNTIME_DIR");
    if (!own && !run) return -1;
    int n = own ? snprintf(at.sun_path, sizeof at.sun_path, "%s/menu.sock", own) : snprintf(at.sun_path, sizeof at.sun_path, "%s/kvarts/menu.sock", run);
    if (n < 0 || n >= (int)sizeof at.sun_path) return -1;
    int fd = socket(AF_UNIX, SOCK_STREAM | SOCK_CLOEXEC | SOCK_NONBLOCK, 0);
    if (fd >= 0 && connect(fd, (struct sockaddr *)&at, sizeof at) < 0) { close(fd); fd = -1; }
    return fd;
}

/// a whole line or nothing that can be used: the menu is given up then
static inline bool kvarts_menu_send(int fd, const char *line, size_t len)
{
    return len <= KVARTS_MENU_MAX_LINE && send(fd, line, len, MSG_NOSIGNAL) == (ssize_t)len;
}
