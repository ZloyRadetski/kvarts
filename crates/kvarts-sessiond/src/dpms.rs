//! Screen power (DPMS) directly over KWin's `org_kde_kwin_dpms_manager` Wayland protocol.
//! Replaces `kscreen-doctor --dpms on|off`, removing the `libkscreen` dependency.

use wayland_client::{
    delegate_noop,
    globals::{registry_queue_init, GlobalListContents},
    protocol::{wl_output::WlOutput, wl_registry},
    Connection, Dispatch, Proxy, QueueHandle,
};
use wayland_protocols_plasma::dpms::client::{
    org_kde_kwin_dpms::{self, Mode, OrgKdeKwinDpms},
    org_kde_kwin_dpms_manager::OrgKdeKwinDpmsManager,
};

struct State {
    supported: Vec<bool>,
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(State: ignore WlOutput);
delegate_noop!(State: ignore OrgKdeKwinDpmsManager);

impl Dispatch<OrgKdeKwinDpms, usize> for State {
    fn event(
        st: &mut Self,
        _: &OrgKdeKwinDpms,
        event: org_kde_kwin_dpms::Event,
        &idx: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let org_kde_kwin_dpms::Event::Supported { supported } = event {
            if let Some(slot) = st.supported.get_mut(idx) {
                *slot = supported != 0;
            }
        }
    }
}

/// Set DPMS power state on all supported outputs via Wayland.
pub fn set(on: bool) -> Result<(), String> {
    let conn = Connection::connect_to_env().map_err(|e| format!("wayland connect: {e}"))?;
    let (globals, mut queue) = registry_queue_init::<State>(&conn).map_err(|e| format!("registry: {e}"))?;
    let qh = queue.handle();

    let mgr: OrgKdeKwinDpmsManager = globals
        .bind(&qh, 1..=1, ())
        .map_err(|e| format!("org_kde_kwin_dpms_manager: {e}"))?;

    let outputs: Vec<WlOutput> = globals.contents().with_list(|list| {
        list.iter()
            .filter(|g| g.interface == WlOutput::interface().name)
            .map(|g| globals.registry().bind::<WlOutput, _, _>(g.name, g.version.min(4), &qh, ()))
            .collect()
    });

    if outputs.is_empty() {
        return Ok(());
    }

    let mut st = State { supported: vec![false; outputs.len()] };
    let handles: Vec<OrgKdeKwinDpms> = outputs
        .iter()
        .enumerate()
        .map(|(i, out)| mgr.get(out, &qh, i))
        .collect();

    queue.roundtrip(&mut st).map_err(|e| format!("roundtrip: {e}"))?;

    let mode = if on { Mode::On } else { Mode::Off } as u32;
    for (dpms, &ok) in handles.iter().zip(st.supported.iter()) {
        if ok {
            dpms.set(mode);
        }
    }
    queue.roundtrip(&mut st).map_err(|e| format!("apply roundtrip: {e}"))?;

    for dpms in handles {
        dpms.release();
    }
    let _ = conn.flush();
    Ok(())
}
