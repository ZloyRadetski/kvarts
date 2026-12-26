import QtQuick
import Kvarts 1.0

// A button that opens the Kvarts file chooser and shows the name of what is chosen:
//
//   FileButton {
//       value: store.data.picture || ""     // a path, "" = none yet
//       what: "image"                       // file | image | video | audio | media | archive | folder
//       onPicked: path => store.set({ picture: path })
//   }
//
//   mode          open (default) | save | folder
//   multiple      allow picking several paths (`pickedMany(paths)` also fires)
//   filters       optional array of `{ id, label, patterns, mimes }`
//   title         the header of the dialog
//   placeholder   the text while there is no value
TextButton {
    id: root
    property string value: ""
    property string what: "file"
    property string mode: ""
    property bool multiple: false
    property var filters: []
    property string title: ""
    property string currentName: ""
    property string placeholder: I18n.tr("Choose…")
    signal picked(string path)
    signal pickedMany(var paths)
    property string tag: ""
    readonly property bool picking: tag !== ""

    text: value ? value.slice(value.lastIndexOf("/") + 1) : placeholder
    asWritten: value !== ""
    on: picking
    // the request outlives a hidden button: the dialog takes the user elsewhere and the answer is still wanted
    Component.onDestruction: if (tag) FilePick.cancel(tag)
    onClicked: {
        if (picking) return
        const mine = FilePick.open({
            what: what,
            mode: mode,
            multiple: multiple,
            filters: filters,
            title: title,
            start: value,
            currentName: currentName
        }, {
            accepted: (path, paths) => {
                root.tag = ""
                root.picked(path)
                root.pickedMany(paths)
            },
            canceled: () => { root.tag = "" }
        })
        tag = mine
    }
}
