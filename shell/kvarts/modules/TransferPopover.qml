import Quickshell
import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// Floating transfer progress popover anchored above the status bar (copy, move, extract, compress).
// Displays percentage, operation summary, live SpeedGraph, ETA, remaining items/bytes, Pause/Cancel,
// and a collapsible details view + multi-job queue selector.
Surface {
    material: "menu"
    id: root
    property var jobs: []
    property var speedsMap: ({})
    property bool open: false
    property bool showDetails: true
    property int selectedIdx: 0

    signal closeRequested()
    signal pauseRequested(string jobId)
    signal resumeRequested(string jobId)
    signal cancelRequested(string jobId)

    readonly property var job: {
        const list = jobs || []
        if (list.length === 0) return null
        const idx = Math.max(0, Math.min(list.length - 1, selectedIdx))
        return list[idx]
    }
    readonly property bool paused: job !== null && job.state === "paused"
    readonly property real frac: {
        if (!job) return 0
        if (job.total_bytes > 0) return Math.min(1, job.done_bytes / job.total_bytes)
        if (job.total_files > 0) return Math.min(1, job.done_files / job.total_files)
        return 0
    }
    readonly property var currentSamples: (job && speedsMap && speedsMap[job.job_id]) ? speedsMap[job.job_id] : []

    readonly property bool isShown: open && job !== null

    Fx {
        id: popFx
        target: root
        shown: root.isShown
        event: "menu"
        edge: "bottom-right"
    }

    visible: popFx.active
    enabled: isShown
    width: 400
    height: col.implicitHeight + 24
    color: Theme.sheet

    function formatBytes(bytes) {
        if (bytes === undefined || bytes === null || bytes < 0) return "0 B"
        if (bytes < 1024) return bytes + " B"
        const units = ["KiB", "MiB", "GiB", "TiB"]
        let v = bytes / 1024
        let u = 0
        while (v >= 1024 && u < units.length - 1) { v /= 1024; u += 1 }
        return (v >= 100 ? v.toFixed(0) : (v >= 10 ? v.toFixed(1) : v.toFixed(1))) + " " + units[u]
    }

    function formatSpeed(bps) {
        if (!bps || bps <= 0) return ""
        return I18n.tr("Speed: %1/s").arg(formatBytes(bps))
    }

    function formatEta(secs) {
        if (!secs || secs <= 0) return I18n.tr("Working out…")
        if (secs < 60) return I18n.tr("%1s left").arg(secs)
        const m = Math.floor(secs / 60)
        const s = secs % 60
        if (m < 60) return I18n.tr("%1m %2s left").arg(m).arg(s)
        const h = Math.floor(m / 60)
        return I18n.tr("%1h %2m left").arg(h).arg(m % 60)
    }

    function shortPath(p) {
        if (!p) return ""
        const home = Quickshell.env("HOME") || ""
        if (home && p.startsWith(home)) return "~" + p.slice(home.length)
        return p
    }

    function destFolderName(p) {
        if (!p || p === "/") return "/"
        const idx = p.lastIndexOf("/")
        return idx >= 0 ? p.slice(idx + 1) : p
    }

    function headline(j) {
        if (!j) return ""
        const title = j.title ? ("“" + j.title + "”") : ""
        const dst = destFolderName(j.dest_dir)
        switch (j.op) {
        case "move":
            return dst ? I18n.tr("Moving %1 to %2").arg(title).arg(dst) : I18n.tr("Moving %1").arg(title)
        case "extract":
            return dst ? I18n.tr("Extracting %1 in %2").arg(title).arg(dst) : I18n.tr("Extracting %1").arg(title)
        case "compress":
            return dst ? I18n.tr("Compressing %1 in %2").arg(title).arg(dst) : I18n.tr("Compressing %1").arg(title)
        default:
            return dst ? I18n.tr("Copying %1 to %2").arg(title).arg(dst) : I18n.tr("Copying %1").arg(title)
        }
    }

    Column {
        id: col
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: 14 }
        spacing: 8

        // Header: percentage + job switcher (if multiple) + close button
        Item {
            width: parent.width
            height: 24

            Row {
                anchors { left: parent.left; verticalCenter: parent.verticalCenter }
                spacing: 8

                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: root.paused
                          ? I18n.tr("%1% · Paused").arg(Math.round(root.frac * 100))
                          : I18n.tr("%1% done").arg(Math.round(root.frac * 100))
                    color: root.paused ? Theme.gold : Theme.inkBright
                    font.family: Theme.fontMono
                    font.pixelSize: Theme.fRow
                    font.weight: Font.Bold
                }

                // Multi-job pager chip
                Surface {
                    visible: (root.jobs || []).length > 1
                    anchors.verticalCenter: parent.verticalCenter
                    width: qRow.implicitWidth + 10
                    height: 20
                    radius: Theme.rTag
                    color: Theme.well
                    border.width: 1
                    border.color: Theme.line

                    Row {
                        id: qRow
                        anchors.centerIn: parent
                        spacing: 6
                        Text {
                            text: "‹"
                            color: Theme.dim
                            font.family: Theme.fontMono; font.pixelSize: Theme.fLabel
                            MouseArea {
                                anchors { fill: parent; margins: -4 }
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.selectedIdx = (root.selectedIdx - 1 + root.jobs.length) % root.jobs.length
                            }
                        }
                        Text {
                            text: (Math.min(root.selectedIdx, root.jobs.length - 1) + 1) + "/" + root.jobs.length
                            color: Theme.inkBright
                            font.family: Theme.fontMono; font.pixelSize: Theme.fLabel
                        }
                        Text {
                            text: "›"
                            color: Theme.dim
                            font.family: Theme.fontMono; font.pixelSize: Theme.fLabel
                            MouseArea {
                                anchors { fill: parent; margins: -4 }
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.selectedIdx = (root.selectedIdx + 1) % root.jobs.length
                            }
                        }
                    }
                }
            }

            Surface {
                anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                width: 24; height: 24
                radius: Theme.radius * Style.button.radius; border.width: 0
                color: closeMa.containsMouse ? Style.quiet.hover.fill : Style.quiet.fill
                Glide { on: closeMa.containsMouse }
                Icon {
                    anchors.centerIn: parent
                    name: "window-close"
                    size: 14
                    color: closeMa.containsMouse ? Theme.inkBright : Theme.dim
                }
                MouseArea {
                    id: closeMa
                    anchors.fill: parent
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: root.closeRequested()
                }
            }
        }

        // Operation headline & current file
        Column {
            width: parent.width
            spacing: 2

            Text {
                width: parent.width
                elide: Text.ElideRight
                text: root.headline(root.job)
                color: Theme.inkBright
                font.family: Theme.fontUi
                font.pixelSize: Theme.fBody
            }

            Text {
                visible: root.job && root.job.current !== ""
                width: parent.width
                elide: Text.ElideMiddle
                text: root.job ? root.job.current : ""
                color: Theme.dim
                font.family: Theme.fontMono
                font.pixelSize: Theme.fLabel
            }
        }

        // Compact progress bar when details are collapsed
        ProgressBar {
            visible: !root.showDetails
            width: parent.width
            value: root.frac
            paused: root.paused
            indeterminate: root.job && root.job.total_bytes === 0 && root.job.total_files <= 1
        }

        // Live speed area graph when details are expanded
        SpeedGraph {
            visible: root.showDetails
            width: parent.width
            height: 68
            samples: root.currentSamples
            paused: root.paused
            speedLabel: root.paused ? I18n.tr("Paused") : root.formatSpeed(root.job ? root.job.speed_bps : 0)
        }

        // ETA + remaining items/bytes + Pause/Cancel buttons
        Item {
            width: parent.width
            height: Math.max(metaCol.implicitHeight, actRow.implicitHeight)

            Column {
                id: metaCol
                anchors { left: parent.left; right: actRow.left; rightMargin: 10; verticalCenter: parent.verticalCenter }
                spacing: 2

                Text {
                    width: parent.width
                    elide: Text.ElideRight
                    text: root.paused ? I18n.tr("Paused") : root.formatEta(root.job ? root.job.eta_secs : 0)
                    color: Theme.inkBright
                    font.family: Theme.fontUi
                    font.pixelSize: Theme.fLabel
                }

                Text {
                    width: parent.width
                    elide: Text.ElideRight
                    text: {
                        const j = root.job
                        if (!j) return ""
                        const leftBytes = Math.max(0, (j.total_bytes || 0) - (j.done_bytes || 0))
                        const itemsPart = I18n.tr("%1 items done").arg(j.done_files || 0)
                        if (j.total_bytes > 0) {
                            return itemsPart + ", " + I18n.tr("%1 of %2 left").arg(root.formatBytes(leftBytes)).arg(root.formatBytes(j.total_bytes))
                        }
                        return itemsPart + " / " + (j.total_files || 0)
                    }
                    color: Theme.dim
                    font.family: Theme.fontMono
                    font.pixelSize: Theme.fLabel
                }
            }

            Row {
                id: actRow
                anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                spacing: 6

                TextButton {
                    text: root.paused ? I18n.tr("Resume") : I18n.tr("Pause")
                    on: root.paused
                    onClicked: {
                        if (!root.job) return
                        if (root.paused) root.resumeRequested(root.job.job_id)
                        else root.pauseRequested(root.job.job_id)
                    }
                }

                TextButton {
                    text: I18n.tr("Cancel")
                    onClicked: {
                        if (root.job) root.cancelRequested(root.job.job_id)
                    }
                }
            }
        }

        // Destination path (expanded)
        Text {
            visible: root.showDetails && root.job && root.job.dest_dir !== ""
            width: parent.width
            elide: Text.ElideMiddle
            text: root.shortPath(root.job ? root.job.dest_dir : "")
            color: Theme.faint
            font.family: Theme.fontMono
            font.pixelSize: Theme.fLabel
        }

        // Toggle details link
        Item {
            width: detRow.implicitWidth
            height: detRow.implicitHeight
            Row {
                id: detRow
                spacing: 4
                Text {
                    text: root.showDetails ? "˄" : "˅"
                    color: detMa.containsMouse ? Theme.inkBright : Theme.dim
                    font.family: Theme.fontMono
                    font.pixelSize: Theme.fLabel
                }
                Text {
                    text: root.showDetails ? I18n.tr("Fewer details") : I18n.tr("More details")
                    color: detMa.containsMouse ? Theme.inkBright : Theme.dim
                    font.family: Theme.fontUi
                    font.pixelSize: Theme.fLabel
                }
            }
            MouseArea {
                id: detMa
                anchors { fill: parent; margins: -4 }
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: root.showDetails = !root.showDetails
            }
        }
    }
}
