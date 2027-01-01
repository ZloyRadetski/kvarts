// Menus of GTK 4 programs (GtkPopoverMenu) are drawn by the Kvarts shell instead of the program.
//
// GTK 4 has no GTK_MODULES any more, but at start it loads every library in <GTK_PATH>/4.0.0/immodules as a GIO
// module. This one adds no input method: it only takes the place of GtkPopoverMenu's `show`.
//
// The rows go to kvarts-wmd (menu.sock, crates/kvarts-wmd/src/menu.rs), what they do stays here: back comes the number of
// a row, and this module presses it. The program keeps the keyboard; while the menu is up its keys are passed on.
// A program never loses its menu: whatever we cannot describe, and whatever the shell does not have on the screen within
// KVARTS_MENU_PATIENCE ms, GTK shows as always. KVARTS_MENU=0 switches the module off, KVARTS_MENU=debug says how long menus took
// (never what is in them).
#include <gio/gio.h>
#include <glib-unix.h>
#include <gtk/gtk.h>
#include "kvarts-menu-client.h"

static void (*native_show)(GtkWidget *) = NULL;
static gboolean debug = FALSE;

// ---- reading the menu

typedef struct {
    gboolean foreign;    // something that is not a row: a slider, a field, a widget of the program
    int rows;
    GString *out;        // JSON
    GPtrArray *items;    // the widgets; a row's id is its place here + 1
} Walk;

static void put_text(GString *out, const char *key, const char *text)
{
    g_string_append_printf(out, "\"%s\":\"", key);
    g_autofree char *s = g_utf8_make_valid(text ? text : "", -1);
    for (const char *c = s; *c; c++) {
        if (*c == '"' || *c == '\\') { g_string_append_c(out, '\\'); g_string_append_c(out, *c); }
        else if ((guchar)*c < 0x20) g_string_append_c(out, ' ');
        else g_string_append_c(out, *c);
    }
    g_string_append_c(out, '"');
}

static void begin_row(Walk *k)
{
    if (k->out->str[k->out->len - 1] != '[') g_string_append_c(k->out, ',');
    if (++k->rows > KVARTS_MENU_MAX_ROWS) k->foreign = TRUE;
}

static gboolean is_a(GtkWidget *w, const char *type)
{
    static GType model_btn = 0;
    GType t = 0;
    if (strcmp(type, "GtkModelButton") == 0) {
        if (!model_btn) model_btn = g_type_from_name(type);
        t = model_btn;
    } else {
        t = g_type_from_name(type);     // private types: known only by name
    }
    return t && g_type_is_a(G_OBJECT_TYPE(w), t);
}

static void rows_of(GtkWidget *box, Walk *k, int depth);

static void row(GtkWidget *w, Walk *k, int depth)
{
    g_autofree char *text = NULL, *accel = NULL, *page = NULL;
    g_autoptr(GtkWidget) popover = NULL;
    gboolean active = FALSE;
    int role = 0;
    g_object_get(w, "text", &text, "accel", &accel, "menu-name", &page, "popover", &popover, "active", &active, "role", &role, NULL);
    if (role == 3) return;                // the "back" row on top of a sliding submenu (GTK_BUTTON_ROLE_TITLE)
    if (depth > KVARTS_MENU_MAX_DEPTH) { k->foreign = TRUE; return; }

    GtkWidget *inside = NULL;
    if (popover) inside = gtk_popover_get_child(GTK_POPOVER(popover));
    else if (page) {
        GtkWidget *stack = gtk_widget_get_ancestor(w, GTK_TYPE_STACK);
        inside = stack ? gtk_stack_get_child_by_name(GTK_STACK(stack), page) : NULL;
    }
    if ((popover || page) && !inside) { k->foreign = TRUE; return; }

    begin_row(k);
    g_ptr_array_add(k->items, g_object_ref(w));
    g_string_append_printf(k->out, "{\"id\":%u,", k->items->len);
    put_text(k->out, "text", text);
    guint key = 0;
    GdkModifierType mods = 0;
    if (accel && gtk_accelerator_parse(accel, &key, &mods) && key) {   // "<Control>Insert" → "Ctrl+Insert"
        char *label = gtk_accelerator_get_label(key, mods);
        g_free(accel);
        accel = label;
    }
    if (accel && *accel) { g_string_append_c(k->out, ','); put_text(k->out, "shortcut", accel); }
    if (active && (role == 1 || role == 2)) g_string_append(k->out, ",\"checked\":true");
    if (role == 1) g_string_append(k->out, ",\"checkable\":true");
    if (!gtk_widget_get_sensitive(w)) g_string_append(k->out, ",\"disabled\":true");
    if (inside) {
        g_string_append(k->out, ",\"submenu\":[");
        rows_of(inside, k, depth + 1);
        g_string_append_c(k->out, ']');
    }
    g_string_append_c(k->out, '}');
}

static void rows_of(GtkWidget *w, Walk *k, int depth)
{
    if (k->foreign) return;
    if (GTK_IS_STACK(w)) {                // only the first page; the others hang on their own rows
        GtkWidget *first = gtk_stack_get_child_by_name(GTK_STACK(w), "main");
        if (first) rows_of(first, k, depth); else k->foreign = TRUE;
        return;
    }
    if (is_a(w, "GtkModelButton")) {
        if (gtk_widget_get_visible(w)) row(w, k, depth);
        return;
    }
    if (GTK_IS_SEPARATOR(w)) {
        if (gtk_widget_get_visible(w)) { begin_row(k); g_string_append(k->out, "{\"sep\":true}"); }
        return;
    }
    if (GTK_IS_LABEL(w)) {
        const char *text = gtk_label_get_text(GTK_LABEL(w));
        if (!gtk_widget_get_visible(w) || !*text) return;
        begin_row(k);
        g_string_append(k->out, "{\"heading\":true,");
        put_text(k->out, "text", text);
        g_string_append_c(k->out, '}');
        return;
    }
    if (GTK_IS_SCROLLED_WINDOW(w) || GTK_IS_VIEWPORT(w) || GTK_IS_BOX(w)) {
        for (GtkWidget *c = gtk_widget_get_first_child(w); c; c = gtk_widget_get_next_sibling(c)) {
            if (!GTK_IS_SCROLLBAR(c)) rows_of(c, k, depth);
        }
        return;
    }
    if (gtk_widget_get_first_child(w)) k->foreign = TRUE;     // an empty spacer is harmless
}

// ---- the menu that is up: one at a time

typedef struct {
    GtkWidget *menu;
    GPtrArray *items;
    GtkWidget *root;                      // the window; its keys are ours while the menu is up
    GtkEventController *keys;
    gulong on_active, on_unmap;
    int fd;
    guint reading, patience;
    gboolean shown;
    GString *in;
    gint64 from;
} Menu;

static Menu *up = NULL;

static void say(Menu *m, const char *line)
{
    if (!kvarts_menu_send(m->fd, line, strlen(line)) && debug) g_printerr("kvarts-menu: not sent\n");
}

typedef enum { QUIET, CLOSED, NATIVE } After;

/// The menu is over. `item`: the row to press. Nothing of `up` is used after this.
static void end(After after, GtkWidget *item)
{
    Menu *m = up;
    if (!m) return;
    up = NULL;
    if (m->reading) g_source_remove(m->reading);
    if (m->patience) g_source_remove(m->patience);
    if (m->keys) gtk_widget_remove_controller(m->root, m->keys);
    g_signal_handler_disconnect(m->root, m->on_active);
    g_signal_handler_disconnect(m->root, m->on_unmap);
    close(m->fd);
    if (item) g_object_ref(item);
    // a program may have taken its widgets apart meanwhile
    gboolean there = gtk_widget_get_root(m->menu) != NULL && gtk_widget_get_mapped(m->root);
    if (there && after == NATIVE) native_show(m->menu);
    if (there && after == CLOSED) {
        // As GTK does: the menu is closed first (the program puts its focus back there), then the action runs
        g_signal_emit_by_name(m->menu, "closed");
        if (item && gtk_widget_get_root(item) && gtk_widget_get_sensitive(item)) g_signal_emit_by_name(item, "clicked");
    }
    g_clear_object(&item);
    g_ptr_array_unref(m->items);
    g_string_free(m->in, TRUE);
    g_object_unref(m->menu);
    g_object_unref(m->root);
    g_free(m);
}

static gboolean on_key(GtkEventControllerKey *c, guint key, guint code, GdkModifierType mods, gpointer data)
{
    static const struct { guint key; const char *name; } names[] = {
        { GDK_KEY_Up, "up" }, { GDK_KEY_KP_Up, "up" }, { GDK_KEY_Down, "down" }, { GDK_KEY_KP_Down, "down" },
        { GDK_KEY_ISO_Left_Tab, "up" }, { GDK_KEY_Tab, "down" }, { GDK_KEY_Left, "left" }, { GDK_KEY_KP_Left, "left" },
        { GDK_KEY_Right, "right" }, { GDK_KEY_KP_Right, "right" }, { GDK_KEY_Home, "home" }, { GDK_KEY_End, "end" },
        { GDK_KEY_Return, "enter" }, { GDK_KEY_KP_Enter, "enter" }, { GDK_KEY_space, "enter" }, { GDK_KEY_Escape, "escape" },
    };
    if (!up || !up->shown) return FALSE;
    for (guint i = 0; i < G_N_ELEMENTS(names); i++) {
        if (names[i].key != key) continue;
        g_autofree char *line = g_strdup_printf("{\"cmd\":\"key\",\"key\":\"%s\"}\n", names[i].name);
        say(up, line);
        break;
    }
    return TRUE;                          // as with GTK's own menu, nothing typed reaches the program
}

static void on_active(GObject *window, GParamSpec *spec, gpointer data)
{
    if (!gtk_window_is_active(GTK_WINDOW(window))) end(CLOSED, NULL);
}

static void on_unmap(GtkWidget *window, gpointer data) { end(QUIET, NULL); }

static gboolean on_patience(gpointer data)
{
    up->patience = 0;
    if (debug) g_printerr("kvarts-menu: the shell is too slow, GTK shows the menu\n");
    end(NATIVE, NULL);
    return G_SOURCE_REMOVE;
}

/// one line of kvarts-wmd (serde_json, no spaces); FALSE: the menu is over
static gboolean on_line(const char *line)
{
    if (strstr(line, "\"type\":\"shown\"")) {
        if (debug) g_printerr("kvarts-menu: on the screen after %d ms\n", (int)((g_get_monotonic_time() - up->from) / 1000));
        up->shown = TRUE;
        g_clear_handle_id(&up->patience, g_source_remove);
    } else if (strstr(line, "\"type\":\"activate\"")) {
        const char *id = strstr(line, "\"id\":");
        guint64 n = id ? g_ascii_strtoull(id + 5, NULL, 10) : 0;
        end(CLOSED, n >= 1 && n <= up->items->len ? g_ptr_array_index(up->items, n - 1) : NULL);
        return FALSE;
    } else if (strstr(line, "\"type\":\"closed\"")) {
        end(up->shown ? CLOSED : NATIVE, NULL);
        return FALSE;
    }
    return TRUE;
}

static gboolean on_read(int fd, GIOCondition cond, gpointer data)
{
    char buf[1024];
    ssize_t n = recv(fd, buf, sizeof buf, MSG_DONTWAIT);
    if (n < 0 && (errno == EAGAIN || errno == EINTR)) return G_SOURCE_CONTINUE;
    if (n <= 0 || up->in->len > 4096) {   // the daemon is gone
        up->reading = 0;
        end(up->shown ? CLOSED : NATIVE, NULL);
        return G_SOURCE_REMOVE;
    }
    g_string_append_len(up->in, buf, n);
    for (char *nl; (nl = memchr(up->in->str, '\n', up->in->len));) {
        g_autofree char *line = g_strndup(up->in->str, nl - up->in->str);
        g_string_erase(up->in, 0, nl - up->in->str + 1);
        guint self = up->reading;
        up->reading = 0;                  // `end` must not remove the source that is running
        if (!on_line(line)) return G_SOURCE_REMOVE;
        up->reading = self;
    }
    return G_SOURCE_CONTINUE;
}

/// Where the menu belongs, counted from the pointer: a program does not know where its window is, and KWin knows where
/// the pointer is. FALSE: the pointer is not over the window.
static gboolean place(GtkWidget *w, GtkWidget *root, GdkRectangle *out)
{
    GtkWidget *parent = gtk_widget_get_parent(w);
    GdkSurface *surface = gtk_native_get_surface(GTK_NATIVE(root));
    GdkSeat *seat = gdk_display_get_default_seat(gtk_widget_get_display(w));
    GdkDevice *pointer = seat ? gdk_seat_get_pointer(seat) : NULL;
    double px, py, tx, ty;
    if (!parent || !surface || !pointer || gtk_widget_get_native(parent) != GTK_NATIVE(root)) return FALSE;
    if (!gdk_surface_get_device_position(surface, pointer, &px, &py, NULL)) return FALSE;
    GdkRectangle at = { 0 };
    if (!gtk_popover_get_pointing_to(GTK_POPOVER(w), &at)) at = (GdkRectangle){ 0, 0, gtk_widget_get_width(parent), gtk_widget_get_height(parent) };
    graphene_point_t p;
    if (!gtk_widget_compute_point(parent, root, &GRAPHENE_POINT_INIT(at.x, at.y), &p)) return FALSE;
    gtk_native_get_surface_transform(GTK_NATIVE(root), &tx, &ty);
    *out = (GdkRectangle){ (int)(p.x + tx - px), (int)(p.y + ty - py), at.width, at.height };
    return TRUE;
}

static gboolean hand_over(GtkWidget *w)
{
    GtkWidget *child = gtk_popover_get_child(GTK_POPOVER(w)), *parent = gtk_widget_get_parent(w);
    GtkWidget *root = GTK_WIDGET(gtk_widget_get_root(w));
    // not: a submenu of a menu GTK is showing, a menu bar (it goes from menu to menu by itself), one that stays open
    if (!child || !parent || !GTK_IS_WINDOW(root) || !gtk_window_is_active(GTK_WINDOW(root)) || !gtk_popover_get_autohide(GTK_POPOVER(w))
        || gtk_widget_get_ancestor(parent, GTK_TYPE_POPOVER) || gtk_widget_get_ancestor(parent, GTK_TYPE_POPOVER_MENU_BAR)
        || !strstr(G_OBJECT_TYPE_NAME(gtk_widget_get_display(w)), "Wayland")) return FALSE;

    GdkRectangle at;
    if (!place(w, root, &at)) return FALSE;
    gint64 from = g_get_monotonic_time();
    Walk k = { .out = g_string_new(NULL), .items = g_ptr_array_new_with_free_func(g_object_unref) };
    g_string_append_printf(k.out, "{\"cmd\":\"open\",\"x\":%d,\"y\":%d,\"w\":%d,\"h\":%d,\"rows\":[", at.x, at.y, at.width, at.height);
    rows_of(child, &k, 1);
    g_string_append(k.out, "]}\n");
    int fd = k.foreign || !k.items->len || k.out->len > KVARTS_MENU_MAX_LINE ? -1 : kvarts_menu_connect();
    if (fd >= 0 && !kvarts_menu_send(fd, k.out->str, k.out->len)) { close(fd); fd = -1; }
    g_string_free(k.out, TRUE);
    if (fd < 0) { g_ptr_array_unref(k.items); return FALSE; }

    up = g_new0(Menu, 1);
    up->menu = g_object_ref(w);
    up->root = g_object_ref(root);
    up->items = k.items;
    up->fd = fd;
    up->in = g_string_new(NULL);
    up->from = from;
    up->keys = gtk_event_controller_key_new();
    gtk_event_controller_set_propagation_phase(up->keys, GTK_PHASE_CAPTURE);
    g_signal_connect(up->keys, "key-pressed", G_CALLBACK(on_key), NULL);
    gtk_widget_add_controller(root, up->keys);
    up->on_active = g_signal_connect(root, "notify::is-active", G_CALLBACK(on_active), NULL);
    up->on_unmap = g_signal_connect(root, "unmap", G_CALLBACK(on_unmap), NULL);
    up->reading = g_unix_fd_add_full(G_PRIORITY_HIGH, fd, G_IO_IN | G_IO_HUP | G_IO_ERR, on_read, NULL, NULL);
    up->patience = g_timeout_add(KVARTS_MENU_PATIENCE, on_patience, NULL);
    return TRUE;
}

static void menu_show(GtkWidget *w)
{
    end(CLOSED, NULL);
    if (G_OBJECT_TYPE(w) != GTK_TYPE_POPOVER_MENU || !hand_over(w)) native_show(w);
}

static gboolean take_over(gpointer unused)
{
    GtkWidgetClass *c = g_type_class_ref(GTK_TYPE_POPOVER_MENU);     // kept for the life of the program
    native_show = c->show;
    c->show = menu_show;
    return G_SOURCE_REMOVE;
}

G_MODULE_EXPORT void g_io_module_load(GIOModule *module)
{
    const char *how = g_getenv("KVARTS_MENU");
    if (!g_strcmp0(how, "0")) return;
    debug = !g_strcmp0(how, "debug");
    g_type_module_use(G_TYPE_MODULE(module));       // never unloaded: GTK's class points here
    g_idle_add_full(G_PRIORITY_HIGH, take_over, NULL, NULL);   // GTK is still starting now
}

G_MODULE_EXPORT void g_io_module_unload(GIOModule *module) { }

G_MODULE_EXPORT char **g_io_module_query(void)
{
    char *none[] = { NULL };
    return g_strdupv(none);
}
