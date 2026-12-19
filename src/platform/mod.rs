use crate::network::NetInterface;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "android")]
mod android;

#[derive(Clone, Debug)]
pub struct GatewayConfig {
    pub lan_iface: NetInterface,
    pub vpn_iface: NetInterface,
    pub clamp_mss: bool,
}

#[derive(Clone, Debug)]
pub struct PlatformCapabilities {
    pub os_name: &'static str,
    pub requires_root: bool,
    pub has_privilege_helper: bool,
    pub note: &'static str,
}

pub fn capabilities() -> PlatformCapabilities {
    #[cfg(target_os = "linux")]
    {
        linux::capabilities()
    }
    #[cfg(target_os = "windows")]
    {
        windows::capabilities()
    }
    #[cfg(target_os = "macos")]
    {
        macos::capabilities()
    }
    #[cfg(target_os = "android")]
    {
        android::capabilities()
    }
}

pub fn discover_interfaces() -> Vec<NetInterface> {
    #[cfg(target_os = "linux")]
    {
        linux::discover_interfaces()
    }
    #[cfg(target_os = "windows")]
    {
        windows::discover_interfaces()
    }
    #[cfg(target_os = "macos")]
    {
        macos::discover_interfaces()
    }
    #[cfg(target_os = "android")]
    {
        android::discover_interfaces()
    }
}

pub fn enable_gateway(cfg: &GatewayConfig) -> Result<String, String> {
    #[cfg(target_os = "linux")]
    {
        linux::enable_gateway(cfg)
    }
    #[cfg(target_os = "windows")]
    {
        windows::enable_gateway(cfg)
    }
    #[cfg(target_os = "macos")]
    {
        macos::enable_gateway(cfg)
    }
    #[cfg(target_os = "android")]
    {
        android::enable_gateway(cfg)
    }
}

pub fn disable_gateway(cfg: &GatewayConfig) -> Result<String, String> {
    #[cfg(target_os = "linux")]
    {
        linux::disable_gateway(cfg)
    }
    #[cfg(target_os = "windows")]
    {
        windows::disable_gateway(cfg)
    }
    #[cfg(target_os = "macos")]
    {
        macos::disable_gateway(cfg)
    }
    #[cfg(target_os = "android")]
    {
        android::disable_gateway(cfg)
    }
}

pub fn is_forwarding_enabled() -> bool {
    #[cfg(target_os = "linux")]
    {
        linux::is_forwarding_enabled()
    }
    #[cfg(target_os = "windows")]
    {
        windows::is_forwarding_enabled()
    }
    #[cfg(target_os = "macos")]
    {
        macos::is_forwarding_enabled()
    }
    #[cfg(target_os = "android")]
    {
        android::is_forwarding_enabled()
    }
}
