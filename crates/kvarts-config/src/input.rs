//! Absolute pointers follow the screen's rotation.
//!
//! A pointer that reports absolute positions — the mouse of a virtual machine (QEMU/VirtualBox/VMware
//! tablet), a remote console (KVM-over-IP, IPMI) — places the cursor where it is over the *unrotated*
//! picture it shows. KWin maps such a device straight onto the rotated desktop, so after rotating the
//! screen the cursor runs off sideways or mirrored. This sets each such device's calibration matrix to
//! the inverse of the rotation. Touchscreens and tablets are left alone: KWin turns them with their
//! screen itself. With several screens a device covers all of them and one matrix cannot undo the
//! rotation of one: then the matrix is reset.
use serde_json::Value as Json;
use std::process::Command;

/// rotation codes: 1 none, 2 left (90° counter-clockwise), 4 inverted, 8 right
/// Accepts both `wm.sock` string rotations ("none"/"left"/"inverted"/"right") and numeric codes.
pub fn rotation_of_single_screen(outputs_json: &Json) -> i64 {
    let on: Vec<&Json> = outputs_json["outputs"].as_array().into_iter().flatten().filter(|o| o["enabled"].as_bool() == Some(true)).collect();
    match on.as_slice() {
        [o] => o["rotation"]
            .as_str()
            .map(|s| match s {
                "left" => 2,
                "inverted" => 4,
                "right" => 8,
                _ => 1,
            })
            .or_else(|| o["rotation"].as_i64())
            .unwrap_or(1),
        _ => 1,
    }
}

/// libinput calibration (`x' = a·u + b·v + c`, `y' = d·u + e·v + f`, all in 0…1) that undoes a rotation,
/// written as KWin's `calibrationMatrix` (a 4×4 matrix row by row, the affine part in its top-left 3×3).
///
/// The screen shows the desktop turned: for `left` the desktop's top-left corner is at the picture's
/// bottom-left, so a point (u, v) of the picture is (1 − v, u) of the desktop.
pub fn matrix(rotation: i64) -> &'static str {
    match rotation {
        2 => "0,-1,1,0,1,0,0,0,0,0,1,0,0,0,0,1",
        4 => "-1,0,1,0,0,-1,1,0,0,0,1,0,0,0,0,1",
        8 => "0,1,0,0,-1,0,1,0,0,0,1,0,0,0,0,1",
        _ => "1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1",
    }
}

fn busctl(args: &[&str]) -> Option<String> {
    // `--`: a matrix starting with "-1" is not an option
    let o = Command::new("timeout").args(["5", "busctl", "--user", "--"]).args(args).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

fn prop(dev: &str, name: &str) -> Option<String> {
    busctl(&["get-property", "org.kde.KWin", &format!("/org/kde/KWin/InputDevice/{dev}"), "org.kde.KWin.InputDevice", name])
}

/// sets every absolute pointer of KWin to the current rotation; returns how many were set
pub fn map_absolute_pointers() -> usize {
    use std::sync::atomic::{AtomicBool, Ordering};
    // calls arriving while one runs are coalesced into one more pass afterwards
    static RUNNING: AtomicBool = AtomicBool::new(false);
    static AGAIN: AtomicBool = AtomicBool::new(false);
    if RUNNING.swap(true, Ordering::AcqRel) {
        AGAIN.store(true, Ordering::Release);
        return 0;
    }
    let mut n = 0;
    loop {
        AGAIN.store(false, Ordering::Release);
        n += map_pass();
        if !AGAIN.load(Ordering::Acquire) {
            break;
        }
    }
    RUNNING.store(false, Ordering::Release);
    n
}

fn map_pass() -> usize {
    // a test session must not touch the real desktop's devices (same switch as apply commands)
    if crate::apply::disabled() {
        return 0;
    }
    if std::env::var_os("WAYLAND_DISPLAY").is_none() {
        return 0;
    }
    let Some(j) = crate::source::wm_outputs_json() else { return 0 };
    let m = matrix(rotation_of_single_screen(&j));
    // `as 6 "event0" "event1" …`
    let Some(list) = busctl(&["get-property", "org.kde.KWin", "/org/kde/KWin/InputDevice", "org.kde.KWin.InputDeviceManager", "devicesSysNames"]) else { return 0 };
    let mut n = 0;
    for dev in list.split('"').skip(1).step_by(2) {
        let yes = |p: &str| prop(dev, p).as_deref() == Some("b true");
        if !yes("pointer") || !yes("supportsCalibrationMatrix") || yes("touch") || yes("tabletTool") {
            continue;
        }
        if prop(dev, "calibrationMatrix").as_deref() == Some(&format!("s \"{m}\"")) {
            continue;
        }
        let path = format!("/org/kde/KWin/InputDevice/{dev}");
        if busctl(&["set-property", "org.kde.KWin", &path, "org.kde.KWin.InputDevice", "calibrationMatrix", "s", m]).is_some() {
            n += 1;
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    /// applies a KWin matrix string the way libinput does (affine part of the first two rows)
    fn apply(m: &str, u: f64, v: f64) -> (f64, f64) {
        let e: Vec<f64> = m.split(',').map(|x| x.parse().unwrap()).collect();
        (e[0] * u + e[1] * v + e[2], e[4] * u + e[5] * v + e[6])
    }

    /// where a point of the desktop (x, y) appears in the picture, for each rotation
    fn shown_at(rot: i64, x: f64, y: f64) -> (f64, f64) {
        match rot {
            2 => (y, 1.0 - x),
            4 => (1.0 - x, 1.0 - y),
            8 => (1.0 - y, x),
            _ => (x, y),
        }
    }

    #[test]
    fn matrices_undo_the_rotation() {
        for rot in [1, 2, 4, 8] {
            for (x, y) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (0.25, 0.75)] {
                let (u, v) = shown_at(rot, x, y);
                let (bx, by) = apply(matrix(rot), u, v);
                assert!((bx - x).abs() < 1e-9 && (by - y).abs() < 1e-9, "rotation {rot}: ({x},{y})");
            }
        }
    }

    #[test]
    fn only_a_single_screen_counts() {
        let one: Json = serde_json::json!({ "outputs": [{ "enabled": true, "rotation": 2 }, { "enabled": false, "rotation": 8 }] });
        let two: Json = serde_json::json!({ "outputs": [{ "enabled": true, "rotation": 2 }, { "enabled": true, "rotation": 1 }] });
        assert_eq!(rotation_of_single_screen(&one), 2);
        assert_eq!(rotation_of_single_screen(&two), 1);
    }
}

#[cfg(test)]
mod tests_more {
    use super::*;
    use serde_json::json;

    fn parse(m: &str) -> Vec<f64> {
        m.split(',').map(|x| x.parse().unwrap()).collect()
    }

    #[test]
    fn matrices_are_4x4_and_unknown_codes_are_the_identity() {
        let ident = matrix(1);
        for r in [0, 3, 5, 6, 7, 9, 16, -1, i64::MAX] {
            assert_eq!(matrix(r), ident, "{r}");
        }
        for r in [1, 2, 4, 8] {
            assert_eq!(parse(matrix(r)).len(), 16, "{r}");
        }
        let all: std::collections::HashSet<_> = [1, 2, 4, 8].iter().map(|r| matrix(*r)).collect();
        assert_eq!(all.len(), 4, "each rotation has its own matrix");
    }

    /// applies the matrix to a point of the picture
    fn apply(rot: i64, u: f64, v: f64) -> (f64, f64) {
        let m = parse(matrix(rot));
        (m[0] * u + m[1] * v + m[2], m[4] * u + m[5] * v + m[6])
    }

    #[test]
    fn matrices_map_the_unit_square_onto_itself() {
        for r in [1, 2, 4, 8] {
            for (u, v) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0), (0.5, 0.5), (0.25, 0.75)] {
                let (x, y) = apply(r, u, v);
                assert!((0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y), "rot {r} ({u},{v}) -> ({x},{y})");
            }
        }
    }

    #[test]
    fn rotations_move_the_corners_as_documented() {
        assert_eq!(apply(1, 0.3, 0.6), (0.3, 0.6));
        // left: a point (u, v) of the picture is (1 - v, u) of the desktop
        assert_eq!(apply(2, 0.0, 0.0), (1.0, 0.0));
        assert_eq!(apply(2, 1.0, 0.0), (1.0, 1.0));
        assert_eq!(apply(2, 0.25, 0.5), (0.5, 0.25));
        // inverted: both axes flip
        assert_eq!(apply(4, 0.0, 0.0), (1.0, 1.0));
        assert_eq!(apply(4, 0.25, 0.5), (0.75, 0.5));
        // right undoes left's quarter turn the other way
        assert_eq!(apply(8, 0.0, 0.0), (0.0, 1.0));
        assert_eq!(apply(8, 0.25, 0.5), (0.5, 0.75));
    }

    #[test]
    fn left_then_right_cancels() {
        for (u, v) in [(0.1, 0.2), (0.9, 0.4), (0.5, 0.5)] {
            let (x, y) = apply(2, u, v);
            let (a, b) = apply(8, x, y);
            assert!((a - u).abs() < 1e-9 && (b - v).abs() < 1e-9, "({u},{v}) -> ({a},{b})");
        }
    }

    #[test]
    fn single_screen_rotation() {
        let one = |rot: serde_json::Value, enabled: serde_json::Value| json!({ "outputs": [{ "enabled": enabled, "rotation": rot }] });
        assert_eq!(rotation_of_single_screen(&one(json!(8), json!(true))), 8);
        assert_eq!(rotation_of_single_screen(&one(json!(2), json!(true))), 2);
        assert_eq!(rotation_of_single_screen(&one(json!(4), json!(false))), 1, "disabled: not the screen");
        assert_eq!(rotation_of_single_screen(&one(json!(4), json!("true"))), 1, "only a real boolean");
        assert_eq!(rotation_of_single_screen(&one(json!("left"), json!(true))), 2);
        assert_eq!(rotation_of_single_screen(&one(json!("inverted"), json!(true))), 4);
        assert_eq!(rotation_of_single_screen(&one(json!("right"), json!(true))), 8);
        assert_eq!(rotation_of_single_screen(&one(json!("bogus"), json!(true))), 1, "unknown string rotation");
        assert_eq!(rotation_of_single_screen(&json!({ "outputs": [{ "enabled": true }] })), 1, "no rotation key");
    }

    #[test]
    fn several_or_no_active_screens_mean_no_rotation() {
        let two = json!({ "outputs": [{ "enabled": true, "rotation": 8 }, { "enabled": true, "rotation": 2 }] });
        assert_eq!(rotation_of_single_screen(&two), 1);
        let one_of_two = json!({ "outputs": [{ "enabled": true, "rotation": 8 }, { "enabled": false, "rotation": 2 }] });
        assert_eq!(rotation_of_single_screen(&one_of_two), 8);
        for j in [json!({}), json!({ "outputs": [] }), json!({ "outputs": null }), json!({ "outputs": {} }), json!(null), json!([]), json!("x"), json!({ "outputs": [1, "a", null] })] {
            assert_eq!(rotation_of_single_screen(&j), 1, "{j}");
        }
    }
}
