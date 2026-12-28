/* LD_PRELOAD: the wall clock stands (almost) still at KVARTS_LOOK_EPOCH, so that clocks and calendars in the pictures
 * do not move between runs. It still creeps 1000 times slower than real time; monotonic clocks are left alone. */
#define _GNU_SOURCE
#include <stdlib.h>
#include <sys/syscall.h>
#include <sys/time.h>
#include <time.h>
#include <unistd.h>

static int fake(struct timespec *ts) {
    const char *e = getenv("KVARTS_LOOK_EPOCH");
    if (!e) return syscall(SYS_clock_gettime, CLOCK_REALTIME, ts);
    struct timespec m;
    syscall(SYS_clock_gettime, CLOCK_MONOTONIC, &m);
    long long ms = m.tv_sec % 1000;   /* under a second in all */
    ts->tv_sec = atoll(e);
    ts->tv_nsec = ms * 1000000;
    return 0;
}
int clock_gettime(clockid_t id, struct timespec *ts) {
    if (id == CLOCK_REALTIME || id == CLOCK_REALTIME_COARSE) return fake(ts);
    return syscall(SYS_clock_gettime, id, ts);
}
int gettimeofday(struct timeval *restrict tv, void *restrict tz) {
    struct timespec t;
    (void)tz;
    fake(&t);
    tv->tv_sec = t.tv_sec;
    tv->tv_usec = t.tv_nsec / 1000;
    return 0;
}
time_t time(time_t *out) {
    struct timespec t;
    fake(&t);
    if (out) *out = t.tv_sec;
    return t.tv_sec;
}
