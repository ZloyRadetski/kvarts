"use strict";

// From the lock screen to the desktop without a cut. The locker quits as soon as the password is right; what it showed last
// stays as a picture and opens into the desktop. Privacy comes first: KWin itself hides every window while the screen is
// locked, and the picture does not move before KWin says it is unlocked. Without this effect the change is a plain cut.
const PATIENCE = 1500;   // ms: a locker that ended without unlocking crashed; its picture must not cover the next one

class Unlock {
    constructor() {
        this.locked = false;
        this.held = [];
        this.load();
        effect.configChanged.connect(() => this.load());
        this.shader = effect.addFragmentShader(Effect.MapTexture, "unlock.frag");
        effects.screenLockingChanged.connect(locked => this.changed(locked));
        effects.windowAdded.connect(window => { if (window.lockScreen) this.drop(); });
        effects.windowClosed.connect(window => { if (window.lockScreen) this.hold(window); });
        effects.windowDeleted.connect(window => { this.held = this.held.filter(h => h.window !== window); });
    }

    load() {
        this.duration = animationTime(effect.readConfig("Duration", 560));
    }

    hold(window) {
        const time = this.duration;
        if (!this.shader || time <= 0) {
            return;
        }
        const id = effect.animate({
            window: window, duration: time, curve: QEasingCurve.InOutSine, keepAlive: true,
            type: Effect.Shader, fragmentShader: this.shader, from: 0.0, to: 1.0,
            frozenTime: this.locked ? 0 : -1,
        });
        this.held.push({ window: window, id: id, since: Date.now() });
    }

    changed(locked) {
        this.locked = locked;
        if (locked) {
            this.drop();
            return;
        }
        for (const h of this.held) {
            if (Date.now() - h.since > PATIENCE) {
                cancel(h.id);
            } else {
                effect.freezeInTime(h.id, -1);
            }
        }
    }

    drop() {
        for (const h of this.held) {
            cancel(h.id);
        }
        this.held = [];
    }
}

new Unlock();
