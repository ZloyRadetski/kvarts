.pragma library
// The address of a file from its path, for Image, Canvas and what else takes one. Here, and not in FilePick only: an
// icon of a disk file needs it too, and must not start the file picker's connection in every process for that.
function of(path) { return path ? "file://" + String(path).split("/").map(encodeURIComponent).join("/") : "" }
