//@ pragma UseQApplication
import Quickshell
import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// Every control in every state, on one window: `kvarts-ctl rice show`, or from the tree
//     QML_IMPORT_PATH=$PWD/shell/qml quickshell -p shell/showcase/shell.qml
// KVARTS_SHOWCASE_SHOT=<png> only writes the picture of the look in use (Preview.qml) there, over KVARTS_SHOWCASE_PICTURE.
// KVARTS_SHOWCASE_PAGE=buttons|rows|shapes|menus|fonts opens a page.
// Hovered and pressed look the same as under a real pointer: `State` draws them with the same tokens.
ShellRoot {
    id: shell
    Binding { target: OwnCode; property: "allowed"; value: true }     // the rice on show may draw its parts
    readonly property string shot: Quickshell.env("KVARTS_SHOWCASE_SHOT") || ""
    LazyLoader {
        active: !!shell.shot
        FloatingWindow {
            title: I18n.tr("Kvarts: every part"); visible: true; color: Theme.sheet
            implicitWidth: 960; implicitHeight: 600
            readonly property bool glass: false
            readonly property var glassPicture: sample.glassPicture
            Preview { id: sample; picture: Quickshell.env("KVARTS_SHOWCASE_PICTURE") || "" }
            // the icons and the first picture for the glass need a moment
            Timer { interval: 1200; running: sample.ready; onTriggered: sample.grabToImage(r => { r.saveToFile(shell.shot); Qt.quit() }, Qt.size(960, 600)) }
        }
    }
    LazyLoader { active: !shell.shot; FloatingWindow {
        id: win
        title: I18n.tr("Kvarts: every part")
        visible: true; color: Theme.sheet
        implicitWidth: 1280; implicitHeight: 860
        property string page: Quickshell.env("KVARTS_SHOWCASE_PAGE") || "buttons"
        readonly property var pages: [
            { id: "controls", text: I18n.tr("Parts"), items: [{ id: "buttons", text: I18n.tr("Buttons and fields") }, { id: "rows", text: I18n.tr("Rows and lists") }, { id: "shapes", text: I18n.tr("Tiles and ornaments") }] },
            { id: "system", text: I18n.tr("System"), items: [{ id: "menus", text: I18n.tr("Menus") }, { id: "fonts", text: I18n.tr("Fonts") }] }]
        readonly property var flat: [].concat(...pages.map(p => p.items))

        component Label: Text { color: Theme.faint; font.family: Theme.fontMono; font.pixelSize: Theme.fMicro; font.letterSpacing: Theme.track; font.capitalization: Theme.caps }
        component Note: Text { color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel; wrapMode: Text.WordWrap }
        // one sample over its name
        component Named: Column {
            id: named
            property string name: ""
            default property alias sample: spot.data
            spacing: 6
            Item { id: spot; width: childrenRect.width; height: Math.max(Theme.ctlH, childrenRect.height) }
            Label { text: named.name }
        }
        // a button as it looks under the pointer or pressed
        component State: Surface {
            property string text: ""
            implicitWidth: st.implicitWidth + 28; implicitHeight: Theme.ctlH; radius: Theme.rCtl
            Text { id: st; anchors.centerIn: parent; text: parent.text; color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fNote; font.weight: Font.DemiBold }
        }
        component Act: Cut { property alias icon: ic.name; width: Theme.ctlH; height: width; size: Theme.rCtl; fill: am.containsMouse ? Theme.raised : "transparent"
            Icon { id: ic; anchors.centerIn: parent; size: 16 } MouseArea { id: am; anchors.fill: parent; hoverEnabled: true } }
        component Panel: Surface { default property alias body: inner.data; color: Theme.paper; implicitHeight: inner.implicitHeight + 32
            Column { id: inner; x: 16; y: 16; width: parent.width - 32; spacing: 12 } }

        MetaStrip {
            id: top
            path: ["Kvarts", I18n.tr("Every part"), (win.flat.find(p => p.id === win.page) || { text: "" }).text]
            facts: [I18n.tr("Corners ") + Theme.radius, GraphicsInfo.api === GraphicsInfo.Software ? "CPU" : "GPU", I18n.tr("Scale ") + Screen.devicePixelRatio]
        }
        Rectangle { id: side; y: top.height; width: 248; height: parent.height - y; color: Theme.paper
            Rectangle { anchors.right: parent.right; width: 1; height: parent.height; color: Theme.line }
            Tree { x: 12; y: 16; width: parent.width - 24; items: win.pages; opened: ["controls", "system"]; current: win.page; onPicked: id => win.page = id }
        }
        Flickable {
            id: flick
            anchors { left: side.right; right: parent.right; top: top.bottom; bottom: parent.bottom }
            contentHeight: body.height + 48; clip: true; boundsBehavior: Flickable.StopAtBounds
            // crosses only where there is nothing else
            CrossGrid { x: 16; y: body.y + body.height + 24; width: Math.floor((flick.width - 32) / cell) * cell; height: Math.max(0, flick.height - y - 16) }
            Loader { id: body; x: 32; y: 24; width: flick.width - 64
                     sourceComponent: ({ buttons, rows, shapes, menus, fonts })[win.page] || buttons }
        }
        TickRuler { visible: flick.contentHeight > flick.height; vertical: true; marked: false; anchors { right: parent.right; rightMargin: 6; top: flick.top; bottom: flick.bottom; margins: 16 }
                    from: flick.visibleArea.yPosition; value: flick.visibleArea.yPosition + flick.visibleArea.heightRatio; color: Theme.dim; tick: 6 }

        component Title: Text { color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: 34; font.weight: Font.Bold; bottomPadding: 8 }

        Component { id: buttons
            Column { spacing: 20
                Title { text: I18n.tr("Buttons and fields") }
                SectionHead { title: I18n.tr("Buttons"); note: "01 / 04" }
                Row { spacing: 24
                    Named { name: I18n.tr("At rest"); TextButton { text: I18n.tr("Change") } }
                    Named { name: I18n.tr("Hovered"); State { text: I18n.tr("Change"); color: Theme.raised } }
                    Named { name: I18n.tr("Pressed"); State { text: I18n.tr("Change"); color: Theme.plate } }
                    Named { name: I18n.tr("Main"); TextButton { text: I18n.tr("Apply"); on: true } }
                    Named { name: I18n.tr("Focus"); State { text: I18n.tr("Change"); color: Theme.button; Corners {} } }
                    Named { name: I18n.tr("Disabled"); TextButton { text: I18n.tr("Change"); enabled: false } }
                    Named { name: I18n.tr("Long"); TextButton { text: I18n.tr("Choose a folder…") } }
                    Named { name: I18n.tr("Quiet, with a sign"); Row { spacing: 2; GlyphButton { quiet: true; icon: "find" } GlyphButton { quiet: true; icon: "split"; chosen: true } GlyphButton { quiet: true; icon: "side-details" } } }
                }
                Row { spacing: 24
                    Named { name: I18n.tr("Icon"); IconButton { fallback: "firefox"; value: "firefox" } }
                    Named { name: I18n.tr("Empty"); IconButton { } }
                    Named { name: I18n.tr("Tag"); Row { spacing: 8; Tag { text: I18n.tr("New") } Tag { text: I18n.tr("On"); on: true } Tag { text: I18n.tr("Error"); danger: true } } }
                    Named { name: I18n.tr("Colour"); Row { spacing: 8; ColorButton { value: "#d8d8d8" } ColorButton { value: "#f0544a" } ColorButton { value: "#3b82f680"; alpha: true } } }
                    Named { name: I18n.tr("Font"); FontButton { width: 220; value: "Onest" } }
                    Named { name: "HitArea (Tab)"; Surface { width: 28; height: 28; color: ha.pressed ? Theme.plate : ha.hovered ? Theme.raised : "transparent"
                                                             Icon { anchors.centerIn: parent; size: 16; name: "edit-copy" }
                                                             HitArea { id: ha; anchors.fill: parent; name: I18n.tr("Copy"); tip: name } } }
                    Named { name: I18n.tr("Cells (Tab, arrows)"); CellGrid { width: 200; count: 28; columns: 7; mark: 9; interactive: true; name: I18n.tr("Days") } }
                }
                SectionHead { title: I18n.tr("Switches"); note: "02 / 04" }
                Row { spacing: 24
                    Named { name: I18n.tr("Off"); Toggle { } }
                    Named { name: I18n.tr("On"); Toggle { checked: true } }
                    Named { name: I18n.tr("Focus"); Toggle { checked: true; Corners {} } }
                    Named { name: I18n.tr("Disabled"); Toggle { enabled: false } }
                    Named { name: I18n.tr("Disabled, on"); Toggle { enabled: false; checked: true } }
                    Named { name: I18n.tr("Framed"); Toggle { framed: true } }
                    Named { name: I18n.tr("One of several"); Segmented { width: 380; current: "b"; options: [{ id: "a", text: I18n.tr("Saving") }, { id: "b", text: I18n.tr("Balance") }, { id: "c", text: I18n.tr("Full power") }] } }
                }
                SectionHead { title: I18n.tr("Fields"); note: "03 / 04" }
                Row { spacing: 24
                    Named { name: I18n.tr("Empty"); Field { width: 220; placeholder: I18n.tr("Search settings") } }
                    Named { name: I18n.tr("Typing"); Field { width: 220; text: I18n.tr("Taskbar"); Component.onCompleted: focusNow() } }
                    Named { name: I18n.tr("Disabled"); Field { width: 220; text: "192.168.0.1"; enabled: false } }
                }
                SectionHead { title: I18n.tr("Levels"); note: "04 / 04" }
                Row { spacing: 32
                    Named { name: I18n.tr("Volume"); LevelSlider { width: 280; value: 0.64; onMoved: v => value = v } }
                    Named { name: I18n.tr("Muted"); LevelSlider { width: 280; value: 0.4; dim: true } }
                    Named { name: I18n.tr("Disabled"); LevelSlider { width: 280; value: 0.4; enabled: false } }
                }
                Row { spacing: 32
                    Named { name: I18n.tr("Progress"); ProgressBar { width: 280; value: 0.7 } }
                    Named { name: I18n.tr("Player"); Row { spacing: 8; MediaButtons { } } }
                }
            }
        }
        Component { id: rows
            Column { spacing: 20
                Title { text: I18n.tr("Rows and lists") }
                Row { spacing: 24
                    Panel { width: 420
                        SectionLabel { text: I18n.tr("Rows of a menu"); note: "05" }
                        Column { width: parent.width; spacing: 2
                            MenuRow { width: parent.width; text: I18n.tr("Headphones"); current: true }
                            MenuRow { width: parent.width; text: I18n.tr("Speakers"); trail: I18n.tr("48 kHz") }
                            Cut { width: parent.width; height: Theme.itemH; size: Theme.rCtl; fill: Theme.raised; MenuRow { width: parent.width; text: I18n.tr("HDMI (hovered)") } }
                            MenuRow { width: parent.width; text: I18n.tr("Screen switched off"); enabled: false }
                            MenuRow { width: parent.width; text: I18n.tr("Remove the device…"); danger: true }
                            MenuRow { width: parent.width; text: I18n.tr("Show hidden"); checkable: true; checked: true }
                            MenuRow { width: parent.width; text: I18n.tr("Do not show"); checkable: true }
                        }
                        SectionLabel { text: I18n.tr("Switches"); action: I18n.tr("Reset") }
                        SwitchRow { width: parent.width; text: I18n.tr("Do not disturb"); sub: I18n.tr("Notifications gather quietly"); checked: true }
                        SwitchRow { width: parent.width; text: I18n.tr("Night light"); sub: I18n.tr("From 21:00 to 7:00") }
                        ListField { width: parent.width; item: "text"; value: [I18n.tr("Moscow"), I18n.tr("Kazan")]; onEdited: v => value = v }
                        ChoiceRow { width: parent.width; text: I18n.tr("Microphone"); current: "a"; options: [{ id: "a", text: I18n.tr("Built in") }, { id: "b", text: I18n.tr("Headset") }] }
                    }
                    Column { spacing: 24
                        Panel { width: 420
                            SectionLabel { text: I18n.tr("Networks"); note: "02" }
                            ExpandRow { width: parent.width; title: "Kvartira 5G"; sub: I18n.tr("Connected"); action: I18n.tr("Disconnect"); actionAlways: true; current: true; opened: true
                                Note { text: I18n.tr("IP 192.168.0.14, gateway 192.168.0.1"); width: 340 } }
                            ExpandRow { width: parent.width; title: "Guest"; sub: I18n.tr("Protected, WPA3"); action: I18n.tr("Connect") }
                            SectionLabel { text: I18n.tr("Levels") }
                            LevelRow { width: parent.width; text: I18n.tr("Speakers"); icon: "audio-volume-high"; value: 0.64; big: true }
                            LevelRow { width: parent.width; text: I18n.tr("Microphone"); icon: "audio-input-microphone"; value: 0.3; dim: true }
                        }
                        Panel { width: 420
                            SectionLabel { text: I18n.tr("December"); note: "2026" }
                            Calendar { width: parent.width }
                        }
                    }
                }
            }
        }
        Component { id: shapes
            Column { spacing: 20
                Title { text: I18n.tr("Tiles and ornaments") }
                SectionHead { title: I18n.tr("Tiles"); note: "01 / 04" }
                Row { spacing: 16
                    Repeater {
                        model: [[I18n.tr("Graphite"), I18n.tr("Dark"), "#191919"], [I18n.tr("Paper"), I18n.tr("Light"), "#e8e6df"], [I18n.tr("Copper"), I18n.tr("Dark"), "#3a2418"], [I18n.tr("Ice"), I18n.tr("Not available"), "#24303a"]]
                        Tile { required property var modelData; required property int index
                            title: modelData[0]; note: modelData[1]; chosen: index === 0; enabled: index < 3
                            Rectangle { anchors.fill: parent; color: modelData[2]
                                Rectangle { x: 12; y: 12; width: 60; height: 4; color: "#808080" } Rectangle { x: 12; y: 22; width: 90; height: 4; color: "#606060" } } }
                    }
                }
                SectionHead { title: I18n.tr("Shapes"); note: "02 / 04" }
                Row { spacing: 24
                    Named { name: I18n.tr("Panel"); Surface { width: 120; height: 80 } }
                    Named { name: I18n.tr("Tile"); Surface { width: 120; height: 80; radius: Theme.rTile; color: Theme.button } }
                    Named { name: I18n.tr("Chosen"); Surface { width: 120; height: 80; radius: Theme.rTile; color: Theme.raised; border.width: 2; border.color: Theme.accent } }
                    Named { name: I18n.tr("Two corners"); Cut { width: 120; height: 80; corners: Cut.TopLeft | Cut.BottomRight; fill: Theme.button; line: Theme.line } }
                    Named { name: I18n.tr("Hole"); Item { width: 120; height: 80; Rectangle { anchors.fill: parent; color: "#7a4a30" } Cut { anchors.fill: parent; hole: true; fill: Theme.sheet; line: Theme.plate } } }
                    Named { name: I18n.tr("Corner marks"); Item { width: 120; height: 80; Corners { gap: 0; arm: 14 } } }
                }
                SectionHead { title: I18n.tr("Ornaments"); note: "03 / 04" }
                Row { spacing: 40
                    Halftone { source: Qt.resolvedUrl("sphere.png"); caption: I18n.tr("Fig. 1"); width: 220; height: 244; framed: true }
                    Column { spacing: 20; width: 360
                        Label { text: I18n.tr("Ruler") }
                        TickRuler { width: 360; value: 0.64 }
                        TickRuler { width: 360; value: 0.7; from: 0.3; marked: false; color: Theme.ink }
                        Label { text: I18n.tr("Colours") }
                        Row { spacing: 6; Repeater { model: [Theme.well, Theme.sheet, Theme.paper, Theme.button, Theme.raised, Theme.line, Theme.plate, Theme.faint, Theme.dim, Theme.ink, Theme.accent]
                            Cut { required property var modelData; width: 27; height: 27; size: Theme.rCtl; fill: modelData; line: Theme.plate } } }
                    }
                    TickRuler { vertical: true; height: 220; value: 0.4 }
                }
                SectionHead { title: I18n.tr("Files"); note: "04 / 04" }
                Row { spacing: 24
                    Named { name: I18n.tr("Folder")
                        Row { spacing: 12
                            property url pic: Qt.resolvedUrl("sphere.png")
                            FolderShape { width: 104 }
                            FolderShape { width: 104; count: 7 }
                            FolderShape { width: 104; count: 1; pictures: [parent.pic] }
                            FolderShape { width: 104; count: 12; pictures: [parent.pic, parent.pic] }
                            FolderShape { width: 104; count: 3; tint: Theme.gold }
                        }
                    }
                    Named { name: I18n.tr("Text"); FileSheet { width: 80; ext: "md"; lines: [I18n.tr("# Plan"), I18n.tr("- boxes"), I18n.tr("- keys")] } }
                    Named { name: I18n.tr("Sound"); FileSheet { width: 80; ext: "flac"; kind: "audio" } }
                    Named { name: I18n.tr("Archive"); FileSheet { width: 80; ext: "zip"; kind: "archive" } }
                }
                Named { name: I18n.tr("What takes the space"); ShareBar { width: 420; current: "a"; parts: [{ id: "a", text: I18n.tr("Images"), note: I18n.tr("71 MB"), value: 71 }, { id: "b", text: I18n.tr("Video"), note: I18n.tr("24 MB"), value: 24 }, { id: "c", text: I18n.tr("Text"), note: I18n.tr("1 MB"), value: 1 }] } }
            }
        }
        Component { id: menus
            Column { spacing: 20
                Title { text: I18n.tr("Menus") }
                Row { spacing: 40
                    Named { name: I18n.tr("Digits in grain"); GrainDigits { text: "64" } }
                    Named { name: I18n.tr("A level in grain"); GrainSlider { width: 300; height: 96; value: 0.64; cell: (x, y, w, h) => y > h * (1 - x / w) ? [5, 1.5, x / w] : null } }
                    Named { name: I18n.tr("Charge of a device"); GrainDevice { width: 96; height: 96; grain: 4; kind: "audio-headset"; charge: 0.6 } }
                    Named { name: I18n.tr("A lit ruler"); MarkedScale { width: 300; height: 24; value: 0.4 } }
                }
                Row { spacing: 40
                    Named { name: I18n.tr("Tip of a button"); GlyphButton { icon: "edit-copy"; Tip { text: I18n.tr("Copy"); shortcut: "Ctrl+C"; hovered: true } } }
                    Named { name: I18n.tr("Message with undo"); Item { width: 380; height: 48; Notice { stay: 600000; anchors.centerIn: parent; Component.onCompleted: say(I18n.tr("3 files moved"), I18n.tr("Undo"), "Ctrl+Z") } } }
                    Named { name: I18n.tr("Heads of a table")
                        TableHead {
                            width: 460; height: 32; sort: "size"; descending: true
                            property var w: ({ size: 90, date: 120 })
                            columns: [{ id: "name", title: I18n.tr("Name") }, { id: "size", title: I18n.tr("Size"), width: w.size, min: 60, max: 200, far: true }, { id: "date", title: I18n.tr("Changed"), width: w.date, min: 80, max: 200 }]
                            onResized: (id, v) => w = Object.assign({}, w, { [id]: v })
                            onSorted: id => { descending = sort === id ? !descending : false; sort = id }
                        }
                    }
                }
                Row { spacing: 40
                    Named { name: I18n.tr("Panel menu: sound")
                        Surface { width: 340; height: 424
                            MenuPane { anchors.fill: parent; title: I18n.tr("Sound")
                                actions: Component { Row { spacing: 4; Act { icon: "document-properties" } Act { icon: "pin" } } }
                                content: Component { MenuColumn { spacing: 8
                                    LevelRow { width: parent.width; text: I18n.tr("Headphones"); icon: "audio-volume-high"; value: 0.64; big: true }
                                    SectionLabel { text: I18n.tr("Output"); note: "01/03" }
                                    MenuRow { width: parent.width; text: I18n.tr("Headphones"); current: true }
                                    MenuRow { width: parent.width; text: I18n.tr("Speakers") }
                                    MenuRow { width: parent.width; text: "HDMI" }
                                    SectionLabel { text: I18n.tr("Programs"); note: "02" }
                                    LevelRow { width: parent.width; text: "Firefox"; app: "firefox"; icon: "audio-volume-medium"; value: 0.48 }
                                    Rectangle { width: parent.width; height: 1; color: Theme.line }
                                    MenuRow { width: parent.width; text: I18n.tr("Sound settings…") }
                                } } } } }
                    Named { name: I18n.tr("Context menu")
                        Item { width: 560; height: 430
                            PopupMenu { id: pm; anchors.fill: parent
                                Component.onCompleted: Qt.callLater(() => show(0, 0, [
                                    { heading: true, text: I18n.tr("File") },
                                    { text: I18n.tr("Open"), icon: "document-open", shortcut: "Enter" },
                                    { text: I18n.tr("Open with"), icon: "applications-other", submenu: [{ text: I18n.tr("Text editor"), icon: "accessories-text-editor" }, { text: I18n.tr("Choose…") }] },
                                    { sep: true },
                                    { text: I18n.tr("Copy"), icon: "edit-copy", shortcut: "Ctrl+C" },
                                    { text: I18n.tr("Paste"), icon: "edit-paste", shortcut: "Ctrl+V", disabled: true },
                                    { text: I18n.tr("Hidden files"), checked: true, shortcut: "Ctrl+H" },
                                    { sep: true },
                                    { text: I18n.tr("Delete for ever…"), icon: "edit-delete", shortcut: "Shift+Del", danger: true }])) } } }
                }
            }
        }
        Component { id: fonts
            Column { spacing: 20
                Title { text: I18n.tr("Fonts") }
                Row { spacing: 24
                    Repeater {
                        model: [[I18n.tr("Variant A"), "Space Grotesk", "Space Mono", I18n.tr("Russian letters: Onest and IBM Plex Mono")], [I18n.tr("Variant B"), "Onest", "IBM Plex Mono", I18n.tr("One font for both alphabets")]]
                        Panel { id: v; required property var modelData; width: 456
                            component U: Text { color: Theme.ink; font.family: v.modelData[1]; font.pixelSize: 15; width: parent.width; wrapMode: Text.WordWrap }
                            component M: Text { color: Theme.dim; font.family: v.modelData[2]; font.pixelSize: 11; font.letterSpacing: Theme.track; font.capitalization: Theme.caps; width: parent.width; elide: Text.ElideRight }
                            SectionLabel { text: v.modelData[0]; note: v.modelData[1] + " + " + v.modelData[2] }
                            U { text: "Цвета и Colors"; font.pixelSize: 34; font.weight: Font.Bold; color: Theme.inkBright }
                            U { text: "Панель задач Taskbar"; font.pixelSize: 20; font.weight: Font.Bold; color: Theme.inkBright }
                            U { text: "Сеть Kvartira 5G подключена через Wi-Fi 6E"; font.weight: Font.Medium }
                            U { text: "Обои меняются каждые 30 минут, folder Pictures/Wallpapers. Программы GTK и Qt берут цвета отсюда."; font.pixelSize: 12; color: Theme.dim }
                            M { text: "Настройки / Вид / Theme" }
                            M { text: "Выход 01 / 03   48 kHz   64 %" }
                            U { text: "0123456789"; font.family: v.modelData[2]; font.pixelSize: 28; color: Theme.inkBright }
                            Note { width: parent.width; text: v.modelData[3] }
                        }
                    }
                }
            }
        }
    } }
}
