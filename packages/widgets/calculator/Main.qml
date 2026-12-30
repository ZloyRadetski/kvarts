import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// A calculator: click the keys or click the line and type; Enter or = gives the result.
Item {
    id: root
    readonly property int cols: 10
    readonly property int rows: 13
    readonly property int minCols: 9
    readonly property int minRows: 11
    readonly property bool front: true
    readonly property bool freeResize: true
    property var store: null
    // what a preset's picture shows in the place of what is kept
    readonly property var sample: ({ line: "128 × 4 + 16" })
    onStoreChanged: take()
    Connections { target: root.store; ignoreUnknownSignals: true; function onReread() { root.take() } }
    function take() { if (store && line.text !== (store.data.line || "")) line.text = store.data.line || "" }

    // + - * / % and brackets, by recursive descent: nothing of the line is ever run as code
    function value(source) {
        const s = source.replace(/\s/g, "").replace(/,/g, ".").replace(/×/g, "*").replace(/÷/g, "/").replace(/−/g, "-")
        let i = 0
        const eat = c => s[i] === c ? (i++, true) : false
        function sum() {
            let v = product()
            for (;;) { if (eat("+")) v += product(); else if (eat("-")) v -= product(); else return v }
        }
        function product() {
            let v = factor()
            for (;;) { if (eat("*")) v *= factor(); else if (eat("/")) v /= factor(); else return v }
        }
        function factor() {
            if (eat("-")) return -factor()
            if (eat("+")) return factor()
            let v
            if (eat("(")) { v = sum(); eat(")") }
            else {
                const m = /^(\d+\.?\d*|\.\d+)/.exec(s.slice(i))
                if (!m) return NaN
                i += m[0].length; v = Number(m[0])
            }
            while (eat("%")) v /= 100
            return v
        }
        const v = sum()
        return i === s.length && isFinite(v) ? v : NaN
    }
    readonly property real result: line.text === "" ? NaN : value(line.text)
    function pretty(v) { return String(Number(v.toPrecision(12))) }
    function press(k) {
        if (k === "C") line.text = ""
        else if (k === "⌫") line.text = line.text.slice(0, -1)
        else if (k === "=") { if (!isNaN(result)) line.text = pretty(result) }
        else line.text += k
    }

    WidgetCard { id: card; anchors.fill: parent }

    Item {
        id: screen
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: 10 }
        height: 58
        Cut { anchors.fill: parent; size: Theme.radius * Style.field.radius; fill: Style.field.fill; line: line.activeFocus ? Style.field.focus.line : Theme.line }
        TextInput {
            id: line
            anchors { left: parent.left; right: parent.right; top: parent.top; margins: 10; topMargin: 6 }
            horizontalAlignment: TextInput.AlignRight
            clip: true; color: Theme.inkBright; selectionColor: Theme.plate
            font.family: Theme.fontMono; font.pixelSize: Theme.fTitle
            onAccepted: root.press("=")
            onTextChanged: if (root.store && text !== (root.store.data.line || "")) root.store.set({ line: text })
        }
        Text {
            anchors { right: parent.right; bottom: parent.bottom; rightMargin: 10; bottomMargin: 6 }
            text: isNaN(root.result) ? "" : "= " + root.pretty(root.result)
            color: Theme.dim; font.family: Theme.fontMono; font.pixelSize: Theme.fBody
        }
    }
    Grid {
        anchors { left: parent.left; right: parent.right; top: screen.bottom; bottom: parent.bottom; margins: 10; topMargin: 8 }
        columns: 4
        spacing: 4
        Repeater {
            model: ["C", "(", ")", "÷", "7", "8", "9", "×", "4", "5", "6", "−", "1", "2", "3", "+", "0", ".", "⌫", "="]
            Cut {
                required property string modelData
                readonly property bool digit: /[0-9.]/.test(modelData)
                width: (parent.width - 3 * parent.spacing) / 4
                height: (parent.height - 4 * parent.spacing) / 5
                size: Theme.radius * Style.button.radius
                fill: modelData === "=" ? Style.button.on.fill : key.pressed ? Style.button.press.fill : key.containsMouse ? Style.button.hover.fill : digit ? Style.button.fill : "transparent"
                Glide { on: key.containsMouse }
                line: modelData === "=" ? Style.button.on.line : Style.button.line
                Text {
                    anchors.centerIn: parent; text: parent.modelData
                    color: parent.modelData === "=" ? Style.button.on.text : parent.digit ? Theme.inkBright : Theme.ink
                    font.family: Theme.fontMono; font.pixelSize: Theme.fRow
                }
                Press { down: key.pressed }
                MouseArea { id: key; anchors.fill: parent; hoverEnabled: true; onClicked: root.press(parent.modelData) }
            }
        }
    }
}
