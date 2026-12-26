//! Screens for the Displays page: read from and applied through kvarts-wmd (wm.sock; it alone knows how the
//! system does that), arranged by drag and drop (snapped edge to edge, no overlaps). Any number of outputs.
use kvarts_proto::{Command, Event, Output, OutputMode, Picture};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub struct Mode {
    pub id: String,
    pub w: i32,
    pub h: i32,
    pub hz: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Out {
    pub name: String,
    /// "ASUSTek COMPUTER INC VG27AQ5A" from the EDID, else the connector name
    pub title: String,
    pub enabled: bool,
    pub x: i32,
    pub y: i32,
    pub mode: String,
    pub scale: f64,
    /// kscreen: 1 none, 2 left, 4 inverted, 8 right
    pub rot: i64,
    /// 1 = primary (the panel / new windows go there first)
    pub priority: i64,
    pub modes: Vec<Mode>,
    pub picture: Picture,
}

impl Out {
    pub fn cur(&self) -> Option<&Mode> {
        self.modes.iter().find(|m| m.id == self.mode)
    }
    /// size in the global (logical) coordinate space: rotated, divided by the scale
    pub fn logical(&self) -> (i32, i32) {
        let (w, h) = self.cur().map(|m| (m.w, m.h)).unwrap_or((1920, 1080));
        let (w, h) = if self.rot == 2 || self.rot == 8 { (h, w) } else { (w, h) };
        let s = if self.scale > 0.0 { self.scale } else { 1.0 };
        ((w as f64 / s).round() as i32, (h as f64 / s).round() as i32)
    }
    pub fn rot_name(&self) -> &'static str {
        match self.rot {
            2 => "left",
            4 => "inverted",
            8 => "right",
            _ => "none",
        }
    }
    pub fn rot_from(n: &str) -> i64 {
        match n {
            "left" => 2,
            "inverted" => 4,
            "right" => 8,
            _ => 1,
        }
    }
    /// distinct resolutions, largest first
    pub fn sizes(&self) -> Vec<(i32, i32)> {
        let mut v: Vec<(i32, i32)> = self.modes.iter().map(|m| (m.w, m.h)).collect();
        v.sort_by(|a, b| (b.0 * b.1).cmp(&(a.0 * a.1)).then(b.0.cmp(&a.0)));
        v.dedup();
        v
    }
    /// refresh rates of the current resolution, fastest first
    pub fn rates(&self) -> Vec<f64> {
        let Some(c) = self.cur() else { return vec![] };
        let mut v: Vec<f64> = self.modes.iter().filter(|m| m.w == c.w && m.h == c.h).map(|m| m.hz).collect();
        v.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
        v.dedup_by(|a, b| (*a - *b).abs() < 0.01);
        v
    }
    /// pick the mode WxH (keeping the refresh rate as close as possible) or the rate at this size
    pub fn set_mode(&mut self, w: i32, h: i32, hz: Option<f64>) {
        let want = hz.or_else(|| self.cur().map(|m| m.hz)).unwrap_or(60.0);
        if let Some(m) = self
            .modes
            .iter()
            .filter(|m| m.w == w && m.h == h)
            .min_by(|a, b| (a.hz - want).abs().partial_cmp(&(b.hz - want).abs()).unwrap_or(std::cmp::Ordering::Equal))
        {
            self.mode = m.id.clone();
        }
    }
}

fn from_proto(o: Output) -> Out {
    Out {
        name: o.name,
        title: o.title,
        enabled: o.enabled,
        x: o.x,
        y: o.y,
        mode: o.mode,
        scale: o.scale,
        rot: Out::rot_from(&o.rotation),
        priority: o.priority as i64,
        modes: o.modes.into_iter().map(|m| Mode { id: m.id, w: m.w, h: m.h, hz: m.hz }).collect(),
        picture: o.picture,
    }
}

fn to_proto(o: &Out) -> Output {
    Output {
        name: o.name.clone(),
        title: o.title.clone(),
        enabled: o.enabled,
        x: o.x,
        y: o.y,
        mode: o.mode.clone(),
        scale: o.scale,
        rotation: o.rot_name().into(),
        priority: o.priority.max(0) as u32,
        modes: o.modes.iter().map(|m| OutputMode { id: m.id.clone(), w: m.w, h: m.h, hz: m.hz }).collect(),
        picture: o.picture.clone(),
    }
}

/// the connected screens (empty when kvarts-wmd does not answer)
pub fn read() -> Vec<Out> {
    kvarts_ipc::blocking::call("wm", &Command::Outputs, Duration::from_secs(6), |e: Event| match e {
        Event::Outputs { outputs } => Some(outputs.into_iter().map(from_proto).collect()),
        _ => None,
    })
    .unwrap_or_default()
}

/// apply the whole layout in one go; true when the backend accepted it
pub fn apply(outs: &[Out]) -> bool {
    applied(Command::ConfigureOutputs { outputs: outs.iter().map(to_proto).collect() })
}

/// the same, but kvarts-wmd puts the old layout back unless `keep` says to keep it within `seconds`
pub fn try_apply(outs: &[Out], seconds: u32) -> bool {
    applied(Command::TryOutputs { outputs: outs.iter().map(to_proto).collect(), seconds })
}

/// the answer to a trial; false when there was nothing left to keep, or going back failed
pub fn keep(keep: bool) -> bool {
    applied(Command::KeepOutputs { keep })
}

fn applied(cmd: Command) -> bool {
    kvarts_ipc::blocking::call("wm", &cmd, Duration::from_secs(20), |e: Event| match e {
        Event::OutputsApplied { ok } => Some(ok),
        _ => None,
    })
    .unwrap_or(false)
}

/// can this change leave a screen nobody can read? Position, brightness and which screen is the main one cannot.
pub fn risky(live: &[Out], new: &[Out]) -> bool {
    new.iter().any(|n| {
        live.iter().find(|o| o.name == n.name).is_some_and(|o| {
            (o.enabled, &o.mode, o.scale, o.rot, &o.picture.hdr, &o.picture.wcg, &o.picture.rgb_range, &o.picture.vrr)
                != (n.enabled, &n.mode, n.scale, n.rot, &n.picture.hdr, &n.picture.wcg, &n.picture.rgb_range, &n.picture.vrr)
        })
    })
}

/// the keyboard's move: put screen `i` on one side of the others ("l", "r", "u", "d")
pub fn to_side(outs: &mut [Out], i: usize, side: &str) {
    let (w, h) = outs[i].logical();
    let others: Vec<(i32, i32, i32, i32)> = outs
        .iter()
        .enumerate()
        .filter(|(j, o)| *j != i && o.enabled)
        .map(|(_, o)| (o.x, o.y, o.logical().0, o.logical().1))
        .collect();
    let left = others.iter().map(|o| o.0).min();
    let (Some(left), Some(top), Some(right), Some(bottom)) =
        (left, others.iter().map(|o| o.1).min(), others.iter().map(|o| o.0 + o.2).max(), others.iter().map(|o| o.1 + o.3).max())
    else {
        return;
    };
    let (x, y) = match side {
        "l" => (left - w, top),
        "r" => (right, top),
        "u" => (left, top - h),
        "d" => (left, bottom),
        _ => return,
    };
    place(outs, i, x, y);
}

fn overlaps(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

/// put output `i` where it was dropped (x, y), glued to the nearest edge of another screen,
/// aligned to its edges or centre when close, never overlapping; then shift all so the top-left is 0,0
pub fn place(outs: &mut [Out], i: usize, x: i32, y: i32) {
    let (w, h) = outs[i].logical();
    let others: Vec<(i32, i32, i32, i32)> = outs
        .iter()
        .enumerate()
        .filter(|(j, o)| *j != i && o.enabled)
        .map(|(_, o)| {
            let (ow, oh) = o.logical();
            (o.x, o.y, ow, oh)
        })
        .collect();
    if others.is_empty() {
        outs[i].x = 0;
        outs[i].y = 0;
        return;
    }
    let mut cands: Vec<(i32, i32)> = vec![];
    for &(ox, oy, ow, oh) in &others {
        // along the shared edge: keep the drop position, but snap to edges / centre when near, and keep some overlap
        let along = |p: i32, o: i32, olen: i32, len: i32| -> i32 {
            let thr = (olen.max(len) as f64 * 0.08) as i32;
            let snapped = [o, o + olen - len, o + (olen - len) / 2].into_iter().find(|c| (p - c).abs() <= thr).unwrap_or(p);
            snapped.clamp(o - len + 1, o + olen - 1)
        };
        cands.push((ox + ow, along(y, oy, oh, h))); // right of it
        cands.push((ox - w, along(y, oy, oh, h))); // left
        cands.push((along(x, ox, ow, w), oy + oh)); // below
        cands.push((along(x, ox, ow, w), oy - h)); // above
    }
    let best = cands
        .into_iter()
        .filter(|&(cx, cy)| !others.iter().any(|&o| overlaps((cx, cy, w, h), o)))
        .min_by_key(|&(cx, cy)| ((cx - x) as i64).pow(2) + ((cy - y) as i64).pow(2));
    if let Some((cx, cy)) = best {
        outs[i].x = cx;
        outs[i].y = cy;
    }
    normalize(outs);
}

pub fn normalize(outs: &mut [Out]) {
    let en = outs.iter().filter(|o| o.enabled);
    let (mx, my) = en.fold((i32::MAX, i32::MAX), |(a, b), o| (a.min(o.x), b.min(o.y)));
    if mx == i32::MAX {
        return;
    }
    for o in outs.iter_mut() {
        o.x -= mx;
        o.y -= my;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn out(name: &str, x: i32, y: i32, w: i32, h: i32) -> Out {
        Out {
            name: name.into(),
            title: name.into(),
            enabled: true,
            x,
            y,
            mode: "1".into(),
            scale: 1.0,
            rot: 1,
            priority: 0,
            modes: vec![Mode { id: "1".into(), w, h, hz: 60.0 }],
            picture: Picture::default(),
        }
    }
    #[test]
    fn snaps_without_overlap() {
        let mut v = vec![out("A", 0, 0, 2560, 1440), out("B", 2560, 0, 1920, 1080), out("C", 0, 1440, 1920, 1080)];
        // drop B on top of A: it must end up glued to an edge, not overlapping
        place(&mut v, 1, 1200, 300);
        let r = |o: &Out| (o.x, o.y, o.logical().0, o.logical().1);
        assert!(!overlaps(r(&v[0]), r(&v[1])) && !overlaps(r(&v[1]), r(&v[2])));
        // drop C near the right of A, slightly off the top: it snaps to the top edge
        place(&mut v, 2, 2700, 40);
        let a = r(&v[0]);
        let c = r(&v[2]);
        assert!(c.0 == a.0 + a.2 || c.1 == a.1 + a.3 || c.0 + c.2 == a.0 || c.1 + c.3 == a.1);
        assert!(v.iter().all(|o| o.x >= 0 && o.y >= 0));
        let back = from_proto(to_proto(&v[2]));
        assert_eq!(back, v[2]);
    }
}

#[cfg(test)]
mod more_tests {
    use super::*;

    fn mode(id: &str, w: i32, h: i32, hz: f64) -> Mode {
        Mode { id: id.into(), w, h, hz }
    }
    fn screen(name: &str, x: i32, y: i32, w: i32, h: i32) -> Out {
        Out {
            name: name.into(),
            title: name.into(),
            enabled: true,
            x,
            y,
            mode: "1".into(),
            scale: 1.0,
            rot: 1,
            priority: 0,
            modes: vec![mode("1", w, h, 60.0)],
            picture: Picture::default(),
        }
    }
    #[test]
    fn only_changes_that_can_blank_a_screen_are_tried() {
        let live = vec![screen("A", 0, 0, 1920, 1080), screen("B", 1920, 0, 1920, 1080)];
        let mut new = live.clone();
        new[1].x = 0;
        new[1].priority = 1;
        new[0].picture.brightness = Some(40);
        assert!(!risky(&live, &new));
        new[0].mode = "2".into();
        assert!(risky(&live, &new));
        new = live.clone();
        new[1].rot = 2;
        assert!(risky(&live, &new));
    }

    #[test]
    fn the_keyboard_moves_a_screen_to_a_side() {
        let mut v = vec![screen("A", 0, 0, 1920, 1080), screen("B", 1920, 0, 1920, 1080)];
        to_side(&mut v, 1, "l");
        assert_eq!((v[0].x, v[1].x), (1920, 0));
        to_side(&mut v, 1, "d");
        assert_eq!((v[1].x, v[1].y), (0, 1080));
    }

    fn multi() -> Out {
        let mut o = screen("DP-1", 0, 0, 2560, 1440);
        o.modes = vec![
            mode("a", 2560, 1440, 144.0),
            mode("b", 2560, 1440, 60.0),
            mode("c", 1920, 1080, 144.0),
            mode("d", 1920, 1080, 60.0),
            mode("e", 1920, 1080, 59.999),
            mode("f", 1280, 720, 60.0),
        ];
        o.mode = "a".into();
        o
    }

    #[test]
    fn rotation_names_round_trip() {
        for (n, name) in [(1, "none"), (2, "left"), (4, "inverted"), (8, "right")] {
            let mut o = screen("A", 0, 0, 10, 10);
            o.rot = n;
            assert_eq!(o.rot_name(), name);
            assert_eq!(Out::rot_from(name), n);
        }
        assert_eq!(Out::rot_from("garbage"), 1);
        assert_eq!(Out::rot_from(""), 1);
        let mut o = screen("A", 0, 0, 10, 10);
        o.rot = 3;
        assert_eq!(o.rot_name(), "none");
    }

    #[test]
    fn logical_size_applies_rotation_and_scale() {
        let mut o = screen("A", 0, 0, 2560, 1440);
        assert_eq!(o.logical(), (2560, 1440));
        o.rot = 2;
        assert_eq!(o.logical(), (1440, 2560));
        o.rot = 8;
        assert_eq!(o.logical(), (1440, 2560));
        o.rot = 4;
        assert_eq!(o.logical(), (2560, 1440));
        o.rot = 1;
        o.scale = 2.0;
        assert_eq!(o.logical(), (1280, 720));
        o.scale = 1.25;
        assert_eq!(o.logical(), (2048, 1152));
    }

    #[test]
    fn logical_size_is_safe_for_bad_scale_or_missing_mode() {
        let mut o = screen("A", 0, 0, 1920, 1080);
        o.scale = 0.0;
        assert_eq!(o.logical(), (1920, 1080));
        o.scale = -2.0;
        assert_eq!(o.logical(), (1920, 1080));
        o.mode = "gone".into();
        assert_eq!(o.logical(), (1920, 1080), "falls back to full HD");
        assert!(o.cur().is_none());
    }

    #[test]
    fn sizes_are_distinct_and_largest_first() {
        assert_eq!(multi().sizes(), vec![(2560, 1440), (1920, 1080), (1280, 720)]);
        let mut o = screen("A", 0, 0, 1, 1);
        o.modes.clear();
        assert!(o.sizes().is_empty());
    }

    #[test]
    fn rates_are_of_the_current_size_fastest_first_without_near_duplicates() {
        let mut o = multi();
        assert_eq!(o.rates(), vec![144.0, 60.0]);
        o.mode = "c".into();
        // 59.999 and 60.0 are one rate for a person
        assert_eq!(o.rates(), vec![144.0, 60.0]);
        o.mode = "gone".into();
        assert!(o.rates().is_empty());
    }

    #[test]
    fn set_mode_keeps_the_nearest_refresh_rate() {
        let mut o = multi();
        o.set_mode(1920, 1080, None);
        assert_eq!(o.mode, "c", "144 Hz was in use, 144 Hz stays");
        o.set_mode(2560, 1440, Some(61.0));
        assert_eq!(o.mode, "b");
        o.set_mode(1280, 720, Some(144.0));
        assert_eq!(o.mode, "f", "only mode at that size");
    }

    #[test]
    fn set_mode_ignores_sizes_the_screen_cannot_do() {
        let mut o = multi();
        o.set_mode(800, 600, None);
        assert_eq!(o.mode, "a");
    }

    #[test]
    fn proto_conversion_keeps_everything() {
        let mut o = multi();
        o.title = "Vendor Model".into();
        o.rot = 8;
        o.scale = 1.5;
        o.priority = 1;
        o.picture.hdr = Some(true);
        o.picture.vrr = Some("always".into());
        let p = to_proto(&o);
        assert_eq!(p.rotation, "right");
        assert_eq!(p.priority, 1);
        assert_eq!(p.modes.len(), 6);
        assert_eq!(from_proto(p), o);
    }

    #[test]
    fn negative_priority_becomes_not_set() {
        let mut o = screen("A", 0, 0, 10, 10);
        o.priority = -5;
        assert_eq!(to_proto(&o).priority, 0);
    }

    #[test]
    fn overlap_is_strict_so_neighbours_may_touch() {
        assert!(overlaps((0, 0, 10, 10), (5, 5, 10, 10)));
        assert!(!overlaps((0, 0, 10, 10), (10, 0, 10, 10)));
        assert!(!overlaps((0, 0, 10, 10), (0, 10, 10, 10)));
        assert!(!overlaps((0, 0, 10, 10), (-10, 0, 10, 10)));
        assert!(overlaps((0, 0, 10, 10), (0, 0, 10, 10)));
        assert!(overlaps((0, 0, 100, 100), (40, 40, 5, 5)), "containment");
    }

    #[test]
    fn normalize_moves_the_top_left_to_origin() {
        let mut v = vec![screen("A", 100, 50, 10, 10), screen("B", 300, 20, 10, 10)];
        normalize(&mut v);
        assert_eq!((v[0].x, v[0].y), (0, 30));
        assert_eq!((v[1].x, v[1].y), (200, 0));
    }

    #[test]
    fn normalize_ignores_disabled_screens_for_the_origin_and_empty_lists() {
        let mut v = vec![screen("A", 100, 100, 10, 10), screen("B", -500, -500, 10, 10)];
        v[1].enabled = false;
        normalize(&mut v);
        assert_eq!((v[0].x, v[0].y), (0, 0));
        assert_eq!((v[1].x, v[1].y), (-600, -600));
        let mut none: Vec<Out> = vec![];
        normalize(&mut none);
        let mut all_off = vec![screen("A", 7, 7, 10, 10)];
        all_off[0].enabled = false;
        normalize(&mut all_off);
        assert_eq!((all_off[0].x, all_off[0].y), (7, 7));
    }

    #[test]
    fn a_lone_screen_goes_to_the_origin() {
        let mut v = vec![screen("A", 500, 500, 1920, 1080)];
        place(&mut v, 0, 900, 900);
        assert_eq!((v[0].x, v[0].y), (0, 0));
    }

    #[test]
    fn dropping_next_to_a_screen_glues_it_to_that_edge() {
        let mut v = vec![screen("A", 0, 0, 1920, 1080), screen("B", 5000, 5000, 1920, 1080)];
        place(&mut v, 1, 1950, 20);
        assert_eq!((v[1].x, v[1].y), (1920, 0), "right of A, snapped to its top edge");
        let mut v = vec![screen("A", 0, 0, 1920, 1080), screen("B", 5000, 5000, 1920, 1080)];
        place(&mut v, 1, 10, 1100);
        assert_eq!((v[1].x, v[1].y), (0, 1080), "below A, snapped to its left edge");
    }

    #[test]
    fn dropping_on_the_left_normalizes_back_to_the_origin() {
        let mut v = vec![screen("A", 0, 0, 1000, 1000), screen("B", 5000, 5000, 500, 500)];
        place(&mut v, 1, -480, 0);
        assert_eq!((v[1].x, v[1].y), (0, 0));
        assert_eq!((v[0].x, v[0].y), (500, 0));
    }

    #[test]
    fn disabled_screens_are_not_obstacles() {
        let mut v = vec![screen("A", 0, 0, 1000, 1000), screen("B", 0, 0, 500, 500), screen("C", 5000, 5000, 500, 500)];
        v[1].enabled = false;
        place(&mut v, 2, 100, 100);
        // glued to A, not pushed around by the disabled B
        let (a, c) = (&v[0], &v[2]);
        assert!(c.x == a.x + 1000 || c.x + 500 == a.x || c.y == a.y + 1000 || c.y + 500 == a.y);
    }

    #[test]
    fn placement_never_overlaps_with_many_screens() {
        let mut v = vec![
            screen("A", 0, 0, 1920, 1080),
            screen("B", 1920, 0, 1920, 1080),
            screen("C", 0, 1080, 1920, 1080),
            screen("D", 9000, 9000, 1280, 720),
        ];
        for (x, y) in [(0, 0), (1000, 500), (1900, 1000), (3000, 100), (-300, -300), (500, 1500)] {
            place(&mut v, 3, x, y);
            let r: Vec<_> = v.iter().map(|o| (o.x, o.y, o.logical().0, o.logical().1)).collect();
            for i in 0..3 {
                assert!(!overlaps(r[3], r[i]), "drop ({x},{y}) overlaps {i}: {r:?}");
            }
            assert!(v.iter().all(|o| o.x >= 0 && o.y >= 0));
        }
    }

    #[test]
    fn placement_respects_scale() {
        let mut v = vec![screen("A", 0, 0, 3840, 2160), screen("B", 9000, 9000, 1920, 1080)];
        v[0].scale = 2.0; // 1920x1080 logical
        place(&mut v, 1, 1930, 0);
        assert_eq!((v[1].x, v[1].y), (1920, 0));
    }
}
