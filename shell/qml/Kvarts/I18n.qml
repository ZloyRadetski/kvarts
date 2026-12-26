pragma Singleton
import Quickshell
import Quickshell.Io
import QtQuick

// Translations. Write text in English and wrap it; it shows in the user's language and follows a
// language change at once (bindings re-evaluate):
//   I18n.tr("Search apps")
//   I18n.tr("Install {name}?", { name: app.name })            placeholders are {name}
//   I18n.trc("button", "Connect")                            same English, other meaning: a context
//   I18n.trn("{n} window", "{n} windows", count)             plurals ({n} is filled in)
// Translations are gettext catalogs: i18n/<lang>.po of Kvarts, of your package (<package>/i18n/),
// or the user's own (~/.local/share/kvarts/i18n/). kvarts-i18n collects the strings into them.
// kvarts-configd merges them for the current language into $XDG_RUNTIME_DIR/kvarts/i18n.json.
Singleton {
    id: root
    // the language shown (`ru`, `pt_BR`, `en` …)
    readonly property string lang: data.lang || "en"
    property var data: ({})

    function fill(s, args) {
        if (!args) return s
        return s.replace(/\{(\w+)\}/g, (m, k) => args[k] !== undefined ? String(args[k]) : m)
    }
    function lookup(key) { const m = root.data.messages; return m ? m[key] : undefined }
    function tr(text, args) {
        const t = lookup(text)
        return fill(typeof t === "string" ? t : text, args)
    }
    function trc(context, text, args) {
        const t = lookup(context + "\u0004" + text)
        return fill(typeof t === "string" ? t : text, args)
    }
    function trn(one, other, n, args) {
        const forms = lookup(one)
        const a = Object.assign({ n: n }, args || {})
        if (!Array.isArray(forms) || forms.length === 0) return fill(n === 1 ? one : other, a)
        const p = root.data.plural || []
        const k = Math.abs(Math.floor(n))
        const i = p.length ? p[k < 200 ? k : 100 + k % 100] : (n === 1 ? 0 : 1)
        return fill(forms[Math.min(i, forms.length - 1)], a)
    }

    FileView {
        path: (Quickshell.env("KVARTS_RUNTIME_DIR") || (Quickshell.env("XDG_RUNTIME_DIR") + "/kvarts")) + "/i18n.json"
        printErrors: false
        watchChanges: true
        onFileChanged: reload()
        onLoaded: { try { root.data = JSON.parse(text()) } catch (e) { root.data = ({}) } }
    }
}
