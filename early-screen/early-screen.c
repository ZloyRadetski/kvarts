/* The boot splash in the picture mode of the login screen, so that nothing changes between them: a monitor is dark for about
 * three seconds whenever its HDR, its refresh rate or its colour depth changes.
 *
 * With -DREAD a program that prints what the monitors get now, a line per monitor:
 *   name WIDTHxHEIGHT@clock HDR-metadata(hex, - for none) and the numbers of EXTRA(- for "this card has none")
 * Otherwise a library for Plymouth, by LD_PRELOAD: it answers for three calls of libdrm. Plymouth is told that the mode in
 * LINES is the one the user wants, and its first picture goes out together with that mode, HDR and a table that turns the
 * splash's plain colours into HDR. The table is the crtc's GAMMA_LUT: every driver has it and KWin puts it back by itself.
 * Whatever does not work out is left to Plymouth, which then starts as it always does.
 *
 * LINES has the same lines with the nits of white after the metadata. What was done is in STATE, a file per monitor. */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>
#include <xf86drm.h>
#include <xf86drmMode.h>

#define LINES "/etc/kvarts/early-screen"
#define STATE "/run/kvarts-early-screen"
/* KWin sets these too, and with some drivers a change of any of them starts the signal again */
static const char *const EXTRA[] = {"Colorspace", "max bpc", "Broadcast RGB", "content type"};
#define EXTRAS 4

static uint32_t prop(int fd, uint32_t obj, uint32_t type, const char *name, uint64_t *value) {
    drmModeObjectProperties *ps = drmModeObjectGetProperties(fd, obj, type);
    uint32_t id = 0;
    for (uint32_t i = 0; ps && i < ps->count_props && !id; i++) {
        drmModePropertyRes *p = drmModeGetProperty(fd, ps->props[i]);
        if (p && !strcmp(p->name, name)) { id = p->prop_id; if (value) *value = ps->prop_values[i]; }
        drmModeFreeProperty(p);
    }
    drmModeFreeObjectProperties(ps);
    return id;
}

static void con_name(drmModeConnector *c, char *to, size_t size) {
    const char *type = drmModeGetConnectorTypeName(c->connector_type);
    snprintf(to, size, "%s-%u", type ? type : "Unknown", c->connector_type_id);
}

#ifdef READ

int main(void) {
    for (int n = 0; n < 16; n++) {
        char path[32]; snprintf(path, sizeof path, "/dev/dri/card%d", n);
        int fd = open(path, O_RDWR | O_CLOEXEC);
        if (fd < 0) continue;
        drmModeRes *r = drmSetClientCap(fd, DRM_CLIENT_CAP_ATOMIC, 1) ? NULL : drmModeGetResources(fd);
        for (int i = 0; r && i < r->count_connectors; i++) {
            drmModeConnector *c = drmModeGetConnectorCurrent(fd, r->connectors[i]);
            drmModeEncoder *e = c && c->connection == DRM_MODE_CONNECTED && c->encoder_id ? drmModeGetEncoder(fd, c->encoder_id) : NULL;
            drmModeCrtc *cr = e && e->crtc_id ? drmModeGetCrtc(fd, e->crtc_id) : NULL;
            if (cr && cr->mode_valid) {
                uint64_t v = 0; char name[32];
                con_name(c, name, sizeof name);
                printf("%s %ux%u@%u ", name, cr->mode.hdisplay, cr->mode.vdisplay, cr->mode.clock);
                prop(fd, c->connector_id, DRM_MODE_OBJECT_CONNECTOR, "HDR_OUTPUT_METADATA", &v);
                drmModePropertyBlobRes *b = v ? drmModeGetPropertyBlob(fd, v) : NULL;
                for (uint32_t k = 0; b && k < b->length; k++) printf("%02x", ((uint8_t *)b->data)[k]);
                if (!b) printf("-");
                for (int k = 0; k < EXTRAS; k++)
                    if (prop(fd, c->connector_id, DRM_MODE_OBJECT_CONNECTOR, EXTRA[k], &v)) printf(" %u", (unsigned)v);
                    else printf(" -");
                printf("\n");
                drmModeFreePropertyBlob(b);
            }
            drmModeFreeCrtc(cr);
            drmModeFreeEncoder(e);
            drmModeFreeConnector(c);
        }
        drmModeFreeResources(r);
        close(fd);
    }
    return 0;
}

#else

typedef struct {
    char name[32], line[512], extra[EXTRAS][12];
    unsigned width, height, clock;
    uint8_t meta[128]; uint32_t meta_size;      /* 0 = no HDR */
    double nits;
    int fd; uint32_t con;                       /* where Plymouth found it */
    int tried, set;
} Want;
static Want wants[16];
static int count = -1;

static void say(const char *name, const char *what) {
    char text[160];
    int fd = open("/dev/kmsg", O_WRONLY | O_CLOEXEC), n = snprintf(text, sizeof text, "<6>kvarts-early-screen: %s: %s\n", name, what);
    if (fd >= 0) { if (write(fd, text, n) < 0) {} close(fd); }
}

static int parse(const char *line, Want *w) {
    char hex[258];
    memset(w, 0, sizeof *w);
    if (sscanf(line, "%31[A-Za-z0-9-] %5ux%5u@%8u %257[0-9a-f-] %lf %11s %11s %11s %11s", w->name, &w->width, &w->height, &w->clock,
               hex, &w->nits, w->extra[0], w->extra[1], w->extra[2], w->extra[3]) != 10) return -1;
    snprintf(w->line, sizeof w->line, "%s", line);
    if (!strcmp(hex, "-")) return 0;
    size_t n = strlen(hex);
    if (n % 2 || n / 2 > sizeof w->meta || strchr(hex, '-') || !(w->nits > 0 && w->nits <= 10000)) return -1;
    for (; w->meta_size < n / 2; w->meta_size++) sscanf(hex + w->meta_size * 2, "%2hhx", &w->meta[w->meta_size]);
    return 0;
}

static void load(void) {
    if (count >= 0) return;
    count = 0;
    char line[512];
    FILE *f = fopen(LINES, "re");
    while (f && count < 16 && fgets(line, sizeof line, f))
        if (parse(line, &wants[count])) say(LINES, "bad line"); else count++;
    if (f) fclose(f);
}

static int same(const Want *w, const drmModeModeInfo *m) {
    return m->hdisplay == w->width && m->vdisplay == w->height && m->clock == w->clock;
}

/* a picture in plain colours, sent as HDR (PQ): white has `nits`, as KWin shows it */
static uint32_t curve(int fd, uint64_t steps, double nits) {
    uint32_t id = 0;
    struct drm_color_lut *t = steps >= 2 && steps <= 1 << 20 ? calloc(steps, sizeof *t) : NULL;
    if (!t) return 0;
    for (uint64_t i = 1; i < steps; i++) {
        double y = pow(nits * pow(i / (steps - 1.0), 2.2) / 10000, 0.1593017578125);
        double v = pow((0.8359375 + 18.8515625 * y) / (1 + 18.6875 * y), 78.84375);
        t[i].red = t[i].green = t[i].blue = (uint16_t)lround(65535 * v);
    }
    if (drmModeCreatePropertyBlob(fd, t, steps * sizeof *t, &id)) id = 0;
    free(t);
    return id;
}

/* the crtc's own plane */
static uint32_t primary(int fd, uint32_t crtc) {
    drmModeRes *r = drmModeGetResources(fd);
    drmModePlaneRes *pr = drmModeGetPlaneResources(fd);
    uint32_t bit = 0, plane = 0;
    for (int k = 0; r && k < r->count_crtcs; k++) if (r->crtcs[k] == crtc) bit = 1u << k;
    for (uint32_t i = 0; pr && i < pr->count_planes && !plane; i++) {
        drmModePlane *p = drmModeGetPlane(fd, pr->planes[i]);
        uint64_t type = 9;
        prop(fd, pr->planes[i], DRM_MODE_OBJECT_PLANE, "type", &type);
        if (p && type == DRM_PLANE_TYPE_PRIMARY && p->possible_crtcs & bit) plane = p->plane_id;
        drmModeFreePlane(p);
    }
    drmModeFreePlaneResources(pr);
    drmModeFreeResources(r);
    return plane;
}

static int add(int fd, drmModeAtomicReq *q, uint32_t obj, uint32_t type, const char *name, uint64_t v) {
    uint32_t id = prop(fd, obj, type, name, NULL);
    if (!id) say(name, "this driver has no such property");
    return id && drmModeAtomicAddProperty(q, obj, id, v) >= 0 ? 0 : -1;
}
#define CON(n, v) add(fd, q, w->con, DRM_MODE_OBJECT_CONNECTOR, n, v)
#define CRTC(n, v) add(fd, q, crtc, DRM_MODE_OBJECT_CRTC, n, v)
#define PLANE(n, v) add(fd, q, plane, DRM_MODE_OBJECT_PLANE, n, v)

/* everything in one step; `only_picture`: the monitor runs already, just another buffer */
static int show(Want *w, int fd, uint32_t crtc, uint32_t fb, uint32_t x, uint32_t y, int only_picture) {
    if (drmSetClientCap(fd, DRM_CLIENT_CAP_ATOMIC, 1)) return -EOPNOTSUPP;
    drmModeAtomicReq *q = drmModeAtomicAlloc();
    uint32_t plane = primary(fd, crtc), blob[3] = {0};
    int r = -EINVAL, bad = !plane || !q;
    if (!bad) {
        bad |= PLANE("FB_ID", fb) | PLANE("CRTC_ID", crtc) | PLANE("SRC_X", (uint64_t)x << 16) | PLANE("SRC_Y", (uint64_t)y << 16);
        bad |= PLANE("SRC_W", (uint64_t)w->width << 16) | PLANE("SRC_H", (uint64_t)w->height << 16);
        bad |= PLANE("CRTC_X", 0) | PLANE("CRTC_Y", 0) | PLANE("CRTC_W", w->width) | PLANE("CRTC_H", w->height);
    }
    if (!bad && !only_picture) {
        /* asked again here: a client that knows atomic, as KWin does, gets the modes with their aspect ratio, a part of the signal */
        drmModeConnector *c = drmModeGetConnectorCurrent(fd, w->con);
        for (int m = 0; c && m < c->count_modes && !blob[0]; m++)
            if (same(w, &c->modes[m]) && drmModeCreatePropertyBlob(fd, &c->modes[m], sizeof c->modes[m], &blob[0])) break;
        drmModeFreeConnector(c);
        bad |= !blob[0] || CON("CRTC_ID", crtc) | CRTC("ACTIVE", 1) | CRTC("MODE_ID", blob[0]);
        for (int k = 0; !bad && k < EXTRAS; k++)
            if (w->extra[k][0] != '-') bad |= CON(EXTRA[k], strtoul(w->extra[k], NULL, 10));
        if (!bad && w->meta_size) {
            uint64_t steps = 0;
            prop(fd, crtc, DRM_MODE_OBJECT_CRTC, "GAMMA_LUT_SIZE", &steps);
            bad |= !(blob[1] = curve(fd, steps, w->nits)) || drmModeCreatePropertyBlob(fd, w->meta, w->meta_size, &blob[2]);
            bad = bad || CRTC("GAMMA_LUT", blob[1]) | CON("HDR_OUTPUT_METADATA", blob[2]);
        }
    }
    if (!bad) r = drmModeAtomicCommit(fd, q, only_picture ? 0 : DRM_MODE_ATOMIC_ALLOW_MODESET, NULL);
    drmModeAtomicFree(q);
    for (int k = 0; k < 3; k++) if (blob[k]) drmModeDestroyPropertyBlob(fd, blob[k]);     /* the picture keeps its own hold */
    drmSetClientCap(fd, DRM_CLIENT_CAP_ATOMIC, 0);          /* as Plymouth had it; this takes the planes with it */
    drmSetClientCap(fd, DRM_CLIENT_CAP_UNIVERSAL_PLANES, 1);
    return r;
}

#define REAL(name) static __typeof__(&name) real; if (!real) real = (__typeof__(&name))dlsym(RTLD_NEXT, #name)

drmModeConnectorPtr drmModeGetConnector(int fd, uint32_t id) {
    REAL(drmModeGetConnector);
    drmModeConnector *c = real(fd, id);
    char name[32];
    if (!c || c->connection != DRM_MODE_CONNECTED) return c;
    load();
    con_name(c, name, sizeof name);
    for (int i = 0; i < count; i++) {
        Want *w = &wants[i];
        int found = -1;
        if (strcmp(w->name, name)) continue;
        for (int m = 0; m < c->count_modes && found < 0; m++) if (same(w, &c->modes[m])) found = m;
        if (found < 0) continue;            /* another monitor is there now */
        for (int m = 0; m < c->count_modes; m++) c->modes[m].type &= ~DRM_MODE_TYPE_USERDEF;
        c->modes[found].type |= DRM_MODE_TYPE_USERDEF;
        if (w->fd != fd || w->con != id) w->tried = w->set = 0;
        w->fd = fd; w->con = id;
    }
    return c;
}

/* Plymouth sets a plain table once, in the way of old programs: on AMD that turns on a colour conversion of its own */
int drmModeCrtcSetGamma(int fd, uint32_t crtc, uint32_t size, const uint16_t *red, const uint16_t *green, const uint16_t *blue) {
    REAL(drmModeCrtcSetGamma);
    for (int i = 0; i < count; i++) if (wants[i].con && wants[i].fd == fd && wants[i].meta_size) return 0;
    return real(fd, crtc, size, red, green, blue);
}

int drmModeSetCrtc(int fd, uint32_t crtc, uint32_t fb, uint32_t x, uint32_t y, uint32_t *cons, int n, drmModeModeInfoPtr mode) {
    REAL(drmModeSetCrtc);
    for (int i = 0; i < count && n == 1 && fb && mode; i++) {
        Want *w = &wants[i];
        if (!w->con || w->fd != fd || w->con != cons[0] || !same(w, mode)) continue;
        if (w->set) {
            drmModeCrtc *now = drmModeGetCrtc(fd, crtc);
            int runs = now && now->mode_valid && same(w, &now->mode);
            drmModeFreeCrtc(now);
            if (runs && !show(w, fd, crtc, fb, x, y, 1)) return 0;
        }
        if (w->tried && !w->set) break;
        int r = show(w, fd, crtc, fb, x, y, 0);
        w->tried = 1;
        w->set = !r;
        say(w->name, r ? strerror(-r) : w->meta_size ? "set, HDR" : "set");
        if (r) break;
        char path[96]; snprintf(path, sizeof path, STATE "/%s", w->name);
        mkdir(STATE, 0755);
        FILE *f = fopen(path, "we");
        if (f) { fputs(w->line, f); fclose(f); }
        return 0;
    }
    return real(fd, crtc, fb, x, y, cons, n, mode);
}

#endif
