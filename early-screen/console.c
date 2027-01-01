/* A library for greetd, by LD_PRELOAD (greetd.conf beside this file). Before the login screen greetd turns the console to text,
 * and at that the kernel puts its own picture and its own refresh rate on the monitors: the splash is gone and they go dark.
 * `kvarts-greeter splash-hold` leaves KEEP when the splash's last picture is to stay. It holds for one call: a login screen that
 * comes later, or greetd giving up, gets the console as always. */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <linux/kd.h>
#include <stdarg.h>
#include <sys/ioctl.h>
#include <unistd.h>

#define KEEP "/run/kvarts-greeter/keep-picture"

int ioctl(int fd, unsigned long request, ...) {
    static int (*real)(int, unsigned long, ...);
    if (!real) real = (int (*)(int, unsigned long, ...))dlsym(RTLD_NEXT, "ioctl");
    va_list rest;
    va_start(rest, request);
    void *arg = va_arg(rest, void *);
    va_end(rest);
    if (request == KDSETMODE && (long)arg == KD_TEXT && !unlink(KEEP)) return 0;
    return real(fd, request, arg);
}
