pragma Singleton
import Quickshell
import Quickshell.Services.UPower
import QtQuick

// Power and battery. The whole API for packages:
//
//   Power.hasBattery                 a laptop battery exists (hide the widget otherwise)
//   Power.percent                    0..100
//   Power.charging                   bool
//   Power.onAC                       true when plugged in (also true on a machine without a battery)
//   Power.low                        percent < 15 and not charging
//   Power.timeToEmpty / timeToFull   seconds, 0 when unknown
//   Power.profile / profiles         "power-saver" | "balanced" | "performance" (needs power-profiles-daemon)
//   Power.setProfile(name)
//
// Today this wraps UPower and the power profiles daemon; packages only see this surface.
Singleton {
    id: root
    readonly property var _bat: UPower.displayDevice
    readonly property bool hasBattery: !!_bat && _bat.isPresent && _bat.isLaptopBattery
    readonly property real percent: hasBattery ? Math.round(_bat.percentage * 100) : 0
    readonly property bool charging: hasBattery && _bat.state === UPowerDeviceState.Charging
    readonly property bool onAC: !UPower.onBattery
    readonly property bool low: hasBattery && percent < 15 && !charging
    readonly property real timeToEmpty: hasBattery ? _bat.timeToEmpty : 0
    readonly property real timeToFull: hasBattery ? _bat.timeToFull : 0

    readonly property var _profiles: ({ "power-saver": PowerProfile.PowerSaver, "balanced": PowerProfile.Balanced, "performance": PowerProfile.Performance })
    readonly property var profiles: PowerProfiles.hasPerformanceProfile ? ["performance", "balanced", "power-saver"] : ["balanced", "power-saver"]
    readonly property string profile: Object.keys(_profiles).find(k => _profiles[k] === PowerProfiles.profile) || ""
    function setProfile(name) { if (name in _profiles) PowerProfiles.profile = _profiles[name] }
}
