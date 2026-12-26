pragma Singleton
import Quickshell
import Quickshell.Services.Mpris
import QtQuick

// Media players (MPRIS). The whole API for packages:
//
//   Media.active                     true when some player exists (collapse the widget when false)
//   Media.players                    [{ name, title, artist, playing }] all players
//   Media.current                    name of the current player
//   Media.canSeek                    the current player lets the position be set
//   Media.title / Media.artist / Media.album / Media.art (image url)   of the current player ("" when none)
//   Media.app                        the player's desktop entry id ("" unknown): its icon is Apps.entry(app)
//   Media.canNext / canPrevious      the player has somewhere to go
//   Media.shuffle / Media.loop       on or off / "none" | "track" | "playlist"; "" when the player has no such thing
//   Media.setShuffle(on) / Media.cycleLoop()   none → playlist → track → none
//   Media.playing                    bool
//   Media.position / Media.length    seconds
//   Media.progress                   0..1
//   Media.playPause() / next() / previous()
//   Media.seek(seconds)              absolute position, when the player allows it
//   Media.select(name)               choose which player is current (default: the one playing, else the first)
//
// Today this wraps Quickshell's MPRIS; packages only see this surface.
Singleton {
    id: root
    property string _chosen: ""
    readonly property var _list: Mpris.players.values
    readonly property var _player: {
        const ps = _list
        return ps.find(p => p.identity === _chosen) || ps.find(p => p.isPlaying) || ps[0] || null
    }

    readonly property bool active: _player !== null
    readonly property string current: _player ? _player.identity : ""
    readonly property bool canSeek: !!_player && _player.canSeek && length > 0
    readonly property var players: _list.map(p => ({ name: p.identity, title: p.trackTitle, artist: p.trackArtist, playing: p.isPlaying }))
    readonly property string title: _player ? _player.trackTitle : ""
    readonly property string artist: _player ? (_player.trackArtist || "") : ""
    readonly property string album: _player ? (_player.trackAlbum || "") : ""
    readonly property string app: _player ? (_player.desktopEntry || "") : ""
    readonly property bool canNext: !!_player && _player.canGoNext
    readonly property bool canPrevious: !!_player && _player.canGoPrevious
    readonly property string shuffle: _player && _player.shuffleSupported ? (_player.shuffle ? "on" : "off") : ""
    readonly property string loop: !_player || !_player.loopSupported ? ""
        : _player.loopState === MprisLoopState.Track ? "track" : _player.loopState === MprisLoopState.Playlist ? "playlist" : "none"
    // some players (Firefox on a YouTube tab) send no cover: take the video's thumbnail then
    readonly property string _pageUrl: _player && _player.metadata ? String(_player.metadata["xesam:url"] || "") : ""
    readonly property string art: {
        if (!_player) return ""
        if (_player.trackArtUrl) return _player.trackArtUrl
        const m = _pageUrl.match(/^https?:\/\/(?:www\.|music\.|m\.)?youtube\.com\/watch\?(?:.*&)?v=([\w-]{11})/) || _pageUrl.match(/^https?:\/\/youtu\.be\/([\w-]{11})/)
        return m ? "https://i.ytimg.com/vi/" + m[1] + "/hqdefault.jpg" : ""
    }
    readonly property bool playing: _player ? _player.isPlaying : false
    readonly property real position: _player ? _player.position : 0
    readonly property real length: _player ? _player.length : 0
    readonly property real progress: length > 0 ? Math.min(1, position / length) : 0

    // MPRIS does not signal the position; poll it while something plays
    property int watchers: 0     // visible progress bars / times (they add themselves)
    onWatchersChanged: if (watchers > 0 && _player) _player.positionChanged()
    Timer { interval: 1000; repeat: true; running: root.playing && root.watchers > 0; onTriggered: root._player.positionChanged() }

    function playPause() { if (_player) _player.togglePlaying() }
    function next() { if (_player) _player.next() }
    function previous() { if (_player) _player.previous() }
    function seek(s) { if (_player && _player.canSeek) _player.position = Math.max(0, s) }
    function select(name) { _chosen = name }
    function setShuffle(on) { if (_player && _player.shuffleSupported) _player.shuffle = on }
    function cycleLoop() {
        if (!_player || !_player.loopSupported) return
        const s = _player.loopState
        _player.loopState = s === MprisLoopState.None ? MprisLoopState.Playlist : s === MprisLoopState.Playlist ? MprisLoopState.Track : MprisLoopState.None
    }
}
