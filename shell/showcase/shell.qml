//@ pragma UseQApplication
import Quickshell
import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// Every control in every state, on one window. The shell never starts it; look at it with
//     QML_IMPORT_PATH=$PWD/shell/qml quickshell -p shell/showcase/shell.qml
// KVARTS_SHOWCASE_PAGE=buttons|rows|shapes|menus|fonts opens a page.
// Hovered and pressed look the same as under a real pointer: `State` draws them with the same tokens.
ShellRoot {
    FloatingWindow {
        id: win
        title: "Kvarts: витрина"
        visible: true; color: Theme.sheet
        implicitWidth: 1280; implicitHeight: 860
        property string page: Quickshell.env("KVARTS_SHOWCASE_PAGE") || "buttons"
        readonly property var pages: [
            { id: "controls", text: "Элементы", items: [{ id: "buttons", text: "Кнопки и поля" }, { id: "rows", text: "Строки и списки" }, { id: "shapes", text: "Плитки и украшения" }] },
            { id: "system", text: "Система", items: [{ id: "menus", text: "Меню" }, { id: "fonts", text: "Шрифты" }] }]
        readonly property var flat: [].concat(...pages.map(p => p.items))

        component Label: Text { color: Theme.faint; font.family: Theme.fontMono; font.pixelSize: Theme.fMicro; font.letterSpacing: Theme.track; font.capitalization: Font.AllUppercase }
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
            path: ["Kvarts", "Витрина", (win.flat.find(p => p.id === win.page) || { text: "" }).text]
            facts: ["Углы " + Theme.radius, GraphicsInfo.api === GraphicsInfo.Software ? "CPU" : "GPU", "Масштаб " + Screen.devicePixelRatio]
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
                Title { text: "Кнопки и поля" }
                SectionHead { title: "Кнопки"; note: "01 / 04" }
                Row { spacing: 24
                    Named { name: "Покой"; TextButton { text: "Изменить" } }
                    Named { name: "Наведение"; State { text: "Изменить"; color: Theme.raised } }
                    Named { name: "Нажато"; State { text: "Изменить"; color: Theme.plate } }
                    Named { name: "Главное"; TextButton { text: "Применить"; on: true } }
                    Named { name: "Фокус"; State { text: "Изменить"; color: Theme.button; Corners {} } }
                    Named { name: "Нельзя"; TextButton { text: "Изменить"; enabled: false } }
                    Named { name: "Длинная"; TextButton { text: "Выбрать папку…" } }
                    Named { name: "Тихие, со знаком"; Row { spacing: 2; GlyphButton { quiet: true; icon: "find" } GlyphButton { quiet: true; icon: "split"; chosen: true } GlyphButton { quiet: true; icon: "side-details" } } }
                }
                Row { spacing: 24
                    Named { name: "Значок"; IconButton { fallback: "firefox"; value: "firefox" } }
                    Named { name: "Пусто"; IconButton { } }
                    Named { name: "Метка"; Row { spacing: 8; Tag { text: "Новое" } Tag { text: "Вкл"; on: true } Tag { text: "Ошибка"; danger: true } } }
                    Named { name: "Цвет"; Row { spacing: 8; ColorButton { value: "#d8d8d8" } ColorButton { value: "#f0544a" } ColorButton { value: "#3b82f680"; alpha: true } } }
                    Named { name: "Шрифт"; FontButton { width: 220; value: "Onest" } }
                    Named { name: "HitArea (Tab)"; Surface { width: 28; height: 28; color: ha.pressed ? Theme.plate : ha.hovered ? Theme.raised : "transparent"
                                                             Icon { anchors.centerIn: parent; size: 16; name: "edit-copy" }
                                                             HitArea { id: ha; anchors.fill: parent; name: "Копировать"; tip: name } } }
                    Named { name: "Клетки (Tab, стрелки)"; CellGrid { width: 200; count: 28; columns: 7; mark: 9; interactive: true; name: "Дни" } }
                }
                SectionHead { title: "Переключатели"; note: "02 / 04" }
                Row { spacing: 24
                    Named { name: "Выкл"; Toggle { } }
                    Named { name: "Вкл"; Toggle { checked: true } }
                    Named { name: "Фокус"; Toggle { checked: true; Corners {} } }
                    Named { name: "Нельзя"; Toggle { enabled: false } }
                    Named { name: "Нельзя, вкл"; Toggle { enabled: false; checked: true } }
                    Named { name: "С рамкой"; Toggle { framed: true } }
                    Named { name: "Один из нескольких"; Segmented { width: 380; current: "b"; options: [{ id: "a", text: "Экономия" }, { id: "b", text: "Баланс" }, { id: "c", text: "Мощность" }] } }
                }
                SectionHead { title: "Поля"; note: "03 / 04" }
                Row { spacing: 24
                    Named { name: "Пустое"; Field { width: 220; placeholder: "Поиск настроек" } }
                    Named { name: "Ввод"; Field { width: 220; text: "Панель задач"; Component.onCompleted: focusNow() } }
                    Named { name: "Нельзя"; Field { width: 220; text: "192.168.0.1"; enabled: false } }
                }
                SectionHead { title: "Уровни"; note: "04 / 04" }
                Row { spacing: 32
                    Named { name: "Громкость"; LevelSlider { width: 280; value: 0.64; onMoved: v => value = v } }
                    Named { name: "Без звука"; LevelSlider { width: 280; value: 0.4; dim: true } }
                    Named { name: "Нельзя"; LevelSlider { width: 280; value: 0.4; enabled: false } }
                }
                Row { spacing: 32
                    Named { name: "Ход"; ProgressBar { width: 280; value: 0.7 } }
                    Named { name: "Плеер"; Row { spacing: 8; MediaButtons { } } }
                }
            }
        }
        Component { id: rows
            Column { spacing: 20
                Title { text: "Строки и списки" }
                Row { spacing: 24
                    Panel { width: 420
                        SectionLabel { text: "Строки меню"; note: "05" }
                        Column { width: parent.width; spacing: 2
                            MenuRow { width: parent.width; text: "Наушники"; current: true }
                            MenuRow { width: parent.width; text: "Колонки"; trail: "48 кГц" }
                            Cut { width: parent.width; height: Theme.itemH; size: Theme.rCtl; fill: Theme.raised; MenuRow { width: parent.width; text: "HDMI (наведение)" } }
                            MenuRow { width: parent.width; text: "Монитор отключён"; enabled: false }
                            MenuRow { width: parent.width; text: "Удалить устройство…"; danger: true }
                            MenuRow { width: parent.width; text: "Показывать скрытые"; checkable: true; checked: true }
                            MenuRow { width: parent.width; text: "Не показывать"; checkable: true }
                        }
                        SectionLabel { text: "Переключатели"; action: "Сбросить" }
                        SwitchRow { width: parent.width; text: "Не беспокоить"; sub: "Уведомления копятся молча"; checked: true }
                        SwitchRow { width: parent.width; text: "Ночной свет"; sub: "С 21:00 до 7:00" }
                        ListField { width: parent.width; item: "text"; value: ["Москва", "Казань"]; onEdited: v => value = v }
                        ChoiceRow { width: parent.width; text: "Микрофон"; current: "a"; options: [{ id: "a", text: "Встроенный" }, { id: "b", text: "Гарнитура" }] }
                    }
                    Column { spacing: 24
                        Panel { width: 420
                            SectionLabel { text: "Сети"; note: "02" }
                            ExpandRow { width: parent.width; title: "Kvartira 5G"; sub: "Подключено"; action: "Отключить"; actionAlways: true; current: true; opened: true
                                Note { text: "IP 192.168.0.14, шлюз 192.168.0.1"; width: 340 } }
                            ExpandRow { width: parent.width; title: "Guest"; sub: "Защищена, WPA3"; action: "Подключить" }
                            SectionLabel { text: "Уровни" }
                            LevelRow { width: parent.width; text: "Колонки"; icon: "audio-volume-high"; value: 0.64; big: true }
                            LevelRow { width: parent.width; text: "Микрофон"; icon: "audio-input-microphone"; value: 0.3; dim: true }
                        }
                        Panel { width: 420
                            SectionLabel { text: "Декабрь"; note: "2026" }
                            Calendar { width: parent.width }
                        }
                    }
                }
            }
        }
        Component { id: shapes
            Column { spacing: 20
                Title { text: "Плитки и украшения" }
                SectionHead { title: "Плитки"; note: "01 / 04" }
                Row { spacing: 16
                    Repeater {
                        model: [["Графит", "Тёмная", "#191919"], ["Бумага", "Светлая", "#e8e6df"], ["Медь", "Тёмная", "#3a2418"], ["Лёд", "Недоступна", "#24303a"]]
                        Tile { required property var modelData; required property int index
                            title: modelData[0]; note: modelData[1]; chosen: index === 0; enabled: index < 3
                            Rectangle { anchors.fill: parent; color: modelData[2]
                                Rectangle { x: 12; y: 12; width: 60; height: 4; color: "#808080" } Rectangle { x: 12; y: 22; width: 90; height: 4; color: "#606060" } } }
                    }
                }
                SectionHead { title: "Формы"; note: "02 / 04" }
                Row { spacing: 24
                    Named { name: "Панель"; Surface { width: 120; height: 80 } }
                    Named { name: "Плитка"; Surface { width: 120; height: 80; radius: Theme.rTile; color: Theme.button } }
                    Named { name: "Выбрано"; Surface { width: 120; height: 80; radius: Theme.rTile; color: Theme.raised; border.width: 2; border.color: Theme.accent } }
                    Named { name: "Два угла"; Cut { width: 120; height: 80; corners: Cut.TopLeft | Cut.BottomRight; fill: Theme.button; line: Theme.line } }
                    Named { name: "Вырез"; Item { width: 120; height: 80; Rectangle { anchors.fill: parent; color: "#7a4a30" } Cut { anchors.fill: parent; hole: true; fill: Theme.sheet; line: Theme.plate } } }
                    Named { name: "Уголки"; Item { width: 120; height: 80; Corners { gap: 0; arm: 14 } } }
                }
                SectionHead { title: "Украшения"; note: "03 / 04" }
                Row { spacing: 40
                    Halftone { source: Qt.resolvedUrl("sphere.png"); caption: "Рис. 1"; width: 220; height: 244; framed: true }
                    Column { spacing: 20; width: 360
                        Label { text: "Линейка" }
                        TickRuler { width: 360; value: 0.64 }
                        TickRuler { width: 360; value: 0.7; from: 0.3; marked: false; color: Theme.ink }
                        Label { text: "Цвета" }
                        Row { spacing: 6; Repeater { model: [Theme.well, Theme.sheet, Theme.paper, Theme.button, Theme.raised, Theme.line, Theme.plate, Theme.faint, Theme.dim, Theme.ink, Theme.accent]
                            Cut { required property var modelData; width: 27; height: 27; size: Theme.rCtl; fill: modelData; line: Theme.plate } } }
                    }
                    TickRuler { vertical: true; height: 220; value: 0.4 }
                }
                SectionHead { title: "Файлы"; note: "04 / 04" }
                Row { spacing: 24
                    Named { name: "Папка"; FolderShape { count: 12; pictures: [Qt.resolvedUrl("sphere.png")] } }
                    Named { name: "Текст"; FileSheet { width: 80; ext: "md"; lines: ["# План", "- коробки", "- ключи"] } }
                    Named { name: "Звук"; FileSheet { width: 80; ext: "flac"; kind: "audio" } }
                    Named { name: "Архив"; FileSheet { width: 80; ext: "zip"; kind: "archive" } }
                    Named { name: "Состав"; ShareBar { width: 420; current: "a"; parts: [{ id: "a", text: "Изображения", note: "71 МБ", value: 71 }, { id: "b", text: "Видео", note: "24 МБ", value: 24 }, { id: "c", text: "Текст", note: "1 МБ", value: 1 }] } }
                }
            }
        }
        Component { id: menus
            Column { spacing: 20
                Title { text: "Меню" }
                Row { spacing: 40
                    Named { name: "Подсказка кнопки"; GlyphButton { icon: "edit-copy"; Tip { text: "Копировать"; shortcut: "Ctrl+C"; hovered: true } } }
                    Named { name: "Сообщение с отменой"; Item { width: 380; height: 48; Notice { stay: 600000; anchors.centerIn: parent; Component.onCompleted: say("Перемещено 3 файла", "Отменить", "Ctrl+Z") } } }
                    Named { name: "Заголовки таблицы"
                        TableHead {
                            width: 460; height: 32; sort: "size"; descending: true
                            property var w: ({ size: 90, date: 120 })
                            columns: [{ id: "name", title: "Название" }, { id: "size", title: "Размер", width: w.size, min: 60, max: 200, far: true }, { id: "date", title: "Изменён", width: w.date, min: 80, max: 200 }]
                            onResized: (id, v) => w = Object.assign({}, w, { [id]: v })
                            onSorted: id => { descending = sort === id ? !descending : false; sort = id }
                        }
                    }
                }
                Row { spacing: 40
                    Named { name: "Меню панели: звук"
                        Surface { width: 340; height: 424
                            MenuPane { anchors.fill: parent; title: "Звук"
                                actions: Component { Row { spacing: 4; Act { icon: "document-properties" } Act { icon: "pin" } } }
                                content: Component { MenuColumn { spacing: 8
                                    LevelRow { width: parent.width; text: "Наушники"; icon: "audio-volume-high"; value: 0.64; big: true }
                                    SectionLabel { text: "Выход"; note: "01/03" }
                                    MenuRow { width: parent.width; text: "Наушники"; current: true }
                                    MenuRow { width: parent.width; text: "Колонки" }
                                    MenuRow { width: parent.width; text: "HDMI" }
                                    SectionLabel { text: "Программы"; note: "02" }
                                    LevelRow { width: parent.width; text: "Firefox"; app: "firefox"; icon: "audio-volume-medium"; value: 0.48 }
                                    Rectangle { width: parent.width; height: 1; color: Theme.line }
                                    MenuRow { width: parent.width; text: "Настройки звука…" }
                                } } } } }
                    Named { name: "Контекстное меню"
                        Item { width: 560; height: 430
                            PopupMenu { id: pm; anchors.fill: parent
                                Component.onCompleted: Qt.callLater(() => show(0, 0, [
                                    { heading: true, text: "Файл" },
                                    { text: "Открыть", icon: "document-open", shortcut: "Enter" },
                                    { text: "Открыть с помощью", icon: "applications-other", submenu: [{ text: "Текстовый редактор", icon: "accessories-text-editor" }, { text: "Выбрать…" }] },
                                    { sep: true },
                                    { text: "Копировать", icon: "edit-copy", shortcut: "Ctrl+C" },
                                    { text: "Вставить", icon: "edit-paste", shortcut: "Ctrl+V", disabled: true },
                                    { text: "Скрытые файлы", checked: true, shortcut: "Ctrl+H" },
                                    { sep: true },
                                    { text: "Удалить навсегда…", icon: "edit-delete", shortcut: "Shift+Del", danger: true }])) } } }
                }
            }
        }
        Component { id: fonts
            Column { spacing: 20
                Title { text: "Шрифты" }
                Row { spacing: 24
                    Repeater {
                        model: [["Вариант А", "Space Grotesk", "Space Mono", "Русские буквы: Onest и IBM Plex Mono"], ["Вариант Б", "Onest", "IBM Plex Mono", "Один шрифт на оба алфавита"]]
                        Panel { id: v; required property var modelData; width: 456
                            component U: Text { color: Theme.ink; font.family: v.modelData[1]; font.pixelSize: 15; width: parent.width; wrapMode: Text.WordWrap }
                            component M: Text { color: Theme.dim; font.family: v.modelData[2]; font.pixelSize: 11; font.letterSpacing: Theme.track; font.capitalization: Font.AllUppercase; width: parent.width; elide: Text.ElideRight }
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
    }
}
