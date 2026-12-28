import QtQuick
import Kvarts 1.0

// How sizes, dates and kinds of files are written: one place for all views.
QtObject {
    readonly property var loc: Qt.locale(I18n.lang)

    // the minutes and seconds of a clock; everything that is counted is written as it is
    function two(n) { return n < 10 ? "0" + n : String(n) }

    function size(bytes) {
        if (!(bytes >= 0)) return ""
        if (bytes < 1024) return I18n.tr("%1 B").arg(bytes)
        const units = [I18n.tr("%1 KB"), I18n.tr("%1 MB"), I18n.tr("%1 GB"), I18n.tr("%1 TB")]
        let v = bytes / 1024
        let u = 0
        while (v >= 1000 && u < units.length - 1) { v /= 1024; u += 1 }
        return units[u].arg(v.toLocaleString(loc, "f", v >= 10 ? 0 : 1))
    }

    function days(ts) {       // how many midnights ago
        const d = new Date(ts * 1000), n = new Date()
        return Math.round((new Date(n.getFullYear(), n.getMonth(), n.getDate()) - new Date(d.getFullYear(), d.getMonth(), d.getDate())) / 86400000)
    }

    function date(ts) {
        if (!ts) return ""
        const d = new Date(ts * 1000)
        const ago = days(ts)
        if (ago === 0) return I18n.tr("Today %1").arg(d.toLocaleString(loc, "HH:mm"))
        if (ago === 1) return I18n.tr("Yesterday %1").arg(d.toLocaleString(loc, "HH:mm"))
        return d.toLocaleString(loc, d.getFullYear() === new Date().getFullYear() ? "d MMM" : "d MMM yyyy")
    }

    function era(ts) {
        const ago = days(ts)
        if (ago <= 0) return I18n.tr("Today")
        if (ago === 1) return I18n.tr("Yesterday")
        if (ago < 7) return I18n.tr("This week")
        if (ago < 31) return I18n.tr("This month")
        return I18n.tr("Earlier")
    }

    function duration(ms) {
        if (!(ms > 0)) return ""
        const t = Math.round(ms / 1000)
        const h = Math.floor(t / 3600)
        return h > 0 ? h + ":" + two(Math.floor(t / 60) % 60) + ":" + two(t % 60) : Math.floor(t / 60) + ":" + two(t % 60)
    }

    // one file
    function kind(e) {
        if (!e) return ""
        if (e.is_dir) return I18n.tr("Folder")
        switch (e.kind) {
        case "image": return I18n.tr("Picture")
        case "video": return I18n.tr("Video")
        case "audio": return I18n.tr("Sound")
        case "archive": return I18n.tr("Archive")
        case "text": return I18n.tr("Text")
        }
        const x = String(e.ext || "").toLowerCase()
        if (["pdf", "doc", "docx", "odt", "rtf", "xls", "xlsx", "ods", "ppt", "pptx", "odp", "epub", "djvu"].indexOf(x) >= 0) return I18n.tr("Document")
        if (["iso", "img", "qcow2", "vdi", "vmdk"].indexOf(x) >= 0) return I18n.tr("Disk image")
        return I18n.tr("File")
    }

    // many of one kind
    function kinds(id) {
        switch (id) {
        case "image": return I18n.tr("Pictures")
        case "video": return I18n.tr("Videos")
        case "audio": return I18n.tr("Sounds")
        case "archive": return I18n.tr("Archives")
        case "text": return I18n.tr("Texts")
        default: return I18n.tr("Other files")
        }
    }

    function items(n) { return I18n.trn("%1 item", "%1 items", n).arg(n) }

    function summary(f) {
        const said = []
        if (f.dirs > 0) said.push(I18n.trn("%1 folder", "%1 folders", f.dirs).arg(f.dirs))
        if (f.files > 0) said.push(I18n.trn("%1 file", "%1 files", f.files).arg(f.files))
        if (f.bytes > 0) said.push(size(f.bytes))
        return said.join(", ")
    }

    function sorted(by) {
        switch (by) {
        case "mtime": return I18n.tr("By date")
        case "size": return I18n.tr("By size")
        case "kind": return I18n.tr("By type")
        default: return I18n.tr("By name")
        }
    }

    // ---- places that are lists and not folders ----

    readonly property var tags: [      // own: the colours a person marks files with; the interface itself has none of them
        { id: "red", text: I18n.trc("tag", "Red"), color: "#d9534a" }, { id: "orange", text: I18n.trc("tag", "Orange"), color: "#d98a3d" },     // data: tag colours
        { id: "yellow", text: I18n.trc("tag", "Yellow"), color: "#cdb23f" }, { id: "green", text: I18n.trc("tag", "Green"), color: "#6aa84f" },     // data: tag colours
        { id: "blue", text: I18n.trc("tag", "Blue"), color: "#4f8fd0" }, { id: "purple", text: I18n.trc("tag", "Purple"), color: "#9a6cc4" },     // data: tag colours
        { id: "grey", text: I18n.trc("tag", "Grey"), color: "#8f8f8f" }     // data: tag colours
    ]
    function tag(id) { return tags.find(t => t.id === id) || null }

    // the name of a folder as it is shown on a tab, in the path and in a tip
    function place(dir, trash) {
        if (!dir || dir === "/") return "/"
        if (dir === "recent:") return I18n.tr("Recents")
        if (dir.startsWith("tag:")) { const t = tag(dir.slice(4)); return t ? t.text : dir.slice(4) }
        if (trash && dir === trash) return I18n.tr("Trash")
        return dir.slice(dir.lastIndexOf("/") + 1)
    }

    // ---- the conditions of a search ----

    readonly property var scopes: [
        { id: "here", text: I18n.trc("search", "Here") },
        { id: "below", text: I18n.trc("search", "In folders below") },
        { id: "home", text: I18n.trc("search", "Everywhere") }
    ]
    readonly property var dates: [
        { id: "", text: I18n.trc("search", "Any date") }, { id: "day", text: I18n.trc("search", "Today") },
        { id: "week", text: I18n.trc("search", "Last 7 days") }, { id: "month", text: I18n.trc("search", "Last 30 days") },
        { id: "year", text: I18n.trc("search", "Last year") }
    ]
    readonly property var sizes: [
        { id: "", text: I18n.trc("search", "Any size") }, { id: "small", text: I18n.trc("search", "Up to 1 MB") },
        { id: "medium", text: I18n.trc("search", "1 to 100 MB") }, { id: "large", text: I18n.trc("search", "100 MB to 1 GB") },
        { id: "huge", text: I18n.trc("search", "Over 1 GB") }
    ]
    function said(list, id) { const o = list.find(x => x.id === id); return o ? o.text : "" }

    // a glyph of our own for a small place: the silhouette tells the kind before the name is read
    readonly property var glyphs: ({
        "kind-book": ["pdf", "epub", "djvu", "fb2", "mobi"],
        "kind-table": ["xls", "xlsx", "ods", "csv", "tsv"],
        "kind-slides": ["ppt", "pptx", "odp", "key"],
        "kind-disk": ["iso", "img", "qcow2", "vdi", "vmdk"],
        "kind-font": ["ttf", "otf", "woff", "woff2"],
        "kind-program": ["appimage", "exe", "msi", "deb", "rpm", "flatpak", "flatpakref", "desktop", "bin", "run"],
        "kind-code": ["c", "h", "cpp", "hpp", "cc", "rs", "py", "js", "ts", "jsx", "tsx", "qml", "sh", "zsh", "fish", "go", "java", "kt", "rb", "php",
                      "html", "css", "scss", "json", "toml", "yaml", "yml", "xml", "lua", "sql", "slint", "cs", "swift", "nix"],
        "file-text": ["txt", "md", "rst", "log", "doc", "docx", "odt", "rtf", "ini", "conf", "cfg"]
    })
    function glyph(e) {
        if (e.is_dir) return "kind-folder"
        const x = String(e.ext || "").toLowerCase()
        for (const g in glyphs) if (glyphs[g].indexOf(x) >= 0) return g
        switch (e.kind) {
        case "image": return "wallpaper"
        case "video": return "kind-film"
        case "audio": return "kind-note"
        case "archive": return "kind-archive"
        case "text": return "file-text"
        }
        return "kind-file"
    }
}
