//! Client code for KDE's output protocols, generated from the XML in `protocols/` (taken from
//! plasma-wayland-protocols master). The wayland-protocols-plasma crate still ships the version before
//! `kde_output_device_registry_v2`, and KWin 6.8 announces screens only through that registry.
#![allow(unused_imports, dead_code, non_upper_case_globals, non_camel_case_types, clippy::all)]

pub mod device {
    use wayland_client;
    use wayland_client::protocol::*;

    pub mod __interfaces {
        use wayland_client::protocol::__interfaces::*;
        wayland_scanner::generate_interfaces!("protocols/kde-output-device-v2.xml");
    }
    use self::__interfaces::*;

    wayland_scanner::generate_client_code!("protocols/kde-output-device-v2.xml");
}

pub mod management {
    use super::device::*;
    use wayland_client;
    use wayland_client::protocol::*;

    pub mod __interfaces {
        use super::super::device::__interfaces::*;
        use wayland_client::protocol::__interfaces::*;
        wayland_scanner::generate_interfaces!("protocols/kde-output-management-v2.xml");
    }
    use self::__interfaces::*;

    wayland_scanner::generate_client_code!("protocols/kde-output-management-v2.xml");
}
