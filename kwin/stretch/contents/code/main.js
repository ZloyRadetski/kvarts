"use strict";

// A window glides from its old place and size to the new one: snapped to a half or a quarter, maximised, restored.
// KWin's own `maximize` effect knows only the maximised state, so a snapped window jumped; this one replaces it
// (scripts/kvarts-kwinfx). A change in the middle of a glide goes on from where the window is seen, not from where it was
// going, so Super + arrows pressed quickly make one movement.

const EASE = {
    OutCubic: t => 1 - Math.pow(1 - t, 3),
    OutQuint: t => 1 - Math.pow(1 - t, 5),
    OutExpo: t => t >= 1 ? 1 : 1 - Math.pow(2, -10 * t),
    InOutCubic: t => t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2,
    OutBack: t => 1 + 2.70158 * Math.pow(t - 1, 3) + 1.70158 * Math.pow(t - 1, 2),
};
const NOTICEABLE = 24;   // px: a terminal rounding its size to whole letters is not a glide
const NEWBORN = 400;     // ms: a new window takes its place at once, the opening animation is not ours
const PULL = 150;        // ms: changes closer together than this are one pull at an edge, not jumps
const PULLED = 2;        // so many of them in a row: a tile may take two steps to its place, a hand makes dozens
const HAND = 200;        // px: the most a pulled edge goes in one change; farther than that is a jump, however soon

class Stretch {
    constructor() {
        this.windows = new Map();
        effect.configChanged.connect(() => this.load());
        effect.animationEnded.connect(window => this.ended(window));
        effects.windowAdded.connect(window => this.manage(window, Date.now()));
        effects.windowDeleted.connect(window => this.windows.delete(window));
        for (const window of effects.stackingOrder) {
            this.manage(window, 0);
        }
        this.load();
    }

    load() {
        this.duration = animationTime(effect.readConfig("Duration", 260));
        const curve = String(effect.readConfig("Curve", "OutCubic"));
        this.curve = curve in EASE ? curve : "OutCubic";
    }

    manage(window, born) {
        if (!window.managed || !(window.normalWindow || window.dialog)) {
            return;
        }
        this.windows.set(window, { born: born, full: window.fullScreen, fade: null, glide: null, run: 0, changed: 0, placed: false });
        window.windowFrameGeometryAboutToChange.connect(w => this.before(w));
        window.windowFrameGeometryChanged.connect((w, old) => this.after(w, old));
        window.windowMaximizedStateAboutToChange.connect(w => this.maximizing(w));
    }

    wanted(window, state) {
        return this.duration > 0 && window.visible && window.onCurrentDesktop && !window.minimized
            && !window.resize && !window.fullScreen && !state.full && Date.now() - state.born > NEWBORN && !this.pulled(state);
    }

    // Steam and others with a frame of their own resize themselves: KWin sees a row of changes and no resize. A glide
    // started by one of them would hold the window at an old size and let its still corner drift.
    pulled(state) {
        return state.run >= PULLED && Date.now() - state.changed < PULL;
    }

    // Maximised or restored: the next change of its frame is that, not a pull, even from Super + wheel spun fast.
    maximizing(window) {
        const state = this.windows.get(window);
        if (state) {
            state.placed = true;
        }
    }

    // the old picture is taken while it is still there; it melts into the new one on the way
    before(window) {
        const state = this.windows.get(window);
        if (!state || window.move || !this.wanted(window, state)) {
            return;
        }
        if (state.fade) {
            cancel(state.fade);
        }
        state.fade = animate({
            window: window,
            duration: this.duration,
            animations: [{ type: Effect.CrossFadePrevious, from: 0.0, to: 1.0, curve: QEasingCurve.OutCubic }]
        });
    }

    after(window, old) {
        const state = this.windows.get(window);
        if (!state) {
            return;
        }
        const time = Date.now();
        const now = window.geometry;
        const jump = state.placed || Math.max(
            Math.abs(now.x - old.x), Math.abs(now.x + now.width - old.x - old.width),
            Math.abs(now.y - old.y), Math.abs(now.y + now.height - old.y - old.height)) > HAND;
        state.placed = false;
        state.run = !window.move && !jump && time - state.changed < PULL ? state.run + 1 : 0;
        state.changed = window.move ? 0 : time;   // a drag that ends in a tile still glides into it
        const wanted = this.wanted(window, state);
        state.full = window.fullScreen;
        const resized = Math.abs(now.width - old.width) >= NOTICEABLE || Math.abs(now.height - old.height) >= NOTICEABLE;
        const moved = Math.abs(now.x - old.x) >= NOTICEABLE || Math.abs(now.y - old.y) >= NOTICEABLE;
        // a window in the hand follows the hand; only its size (dragged out of a half) changes smoothly
        if (!wanted || !(resized || (moved && !window.move))) {
            if (!wanted) {
                this.drop(state, "glide");
            }
            if (!window.move && !state.glide) {
                this.drop(state, "fade");
            }
            return;
        }
        const seen = this.seen(state, old);
        this.drop(state, "glide");
        const from = {
            width: seen.width, height: seen.height,
            dx: seen.x + seen.width / 2 - now.x - now.width / 2,
            dy: seen.y + seen.height / 2 - now.y - now.height / 2,
        };
        window.setData(Effect.WindowForceBlurRole, true);
        state.start = Date.now();
        state.length = this.duration;
        state.ease = EASE[this.curve];
        state.from = from;
        state.glide = animate({
            window: window,
            duration: this.duration,
            animations: [{
                type: Effect.Size, curve: QEasingCurve[this.curve],
                from: { value1: from.width, value2: from.height },
                to: { value1: now.width, value2: now.height }
            }, {
                type: Effect.Translation, curve: QEasingCurve[this.curve],
                from: { value1: from.dx, value2: from.dy },
                to: { value1: 0, value2: 0 }
            }]
        });
        if (state.fade) {
            retarget(state.fade, 1.0, this.duration);   // both end on one frame
        }
    }

    // where the window is on the screen now; `rect`: where KWin has it
    seen(state, rect) {
        const t = state.glide ? (Date.now() - state.start) / state.length : 1;
        if (t >= 1) {
            return rect;
        }
        const left = 1 - state.ease(Math.max(0, t));
        const width = rect.width + (state.from.width - rect.width) * left;
        const height = rect.height + (state.from.height - rect.height) * left;
        return {
            x: rect.x + rect.width / 2 + state.from.dx * left - width / 2,
            y: rect.y + rect.height / 2 + state.from.dy * left - height / 2,
            width: width, height: height,
        };
    }

    drop(state, which) {
        if (state[which]) {
            cancel(state[which]);
            state[which] = null;
        }
    }

    ended(window) {
        const state = this.windows.get(window);
        if (!state || Date.now() - state.start < state.length - 20) {
            return;   // the end of a dropped one: another is on its way
        }
        state.glide = null;
        state.fade = null;
        window.setData(Effect.WindowForceBlurRole, null);
    }
}

new Stretch();
