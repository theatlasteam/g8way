use std::net::Ipv4Addr;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InterfaceKind {
    Vpn,
    Lan,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetInterface {
    pub name: String,
    pub ipv4: String,
    pub prefix_len: u8,
    pub kind: InterfaceKind,
}

impl NetInterface {
    /// Returns the CIDR network address (e.g. "192.168.1.0/24").
    pub fn subnet_cidr(&self) -> String {
        let Ok(ip) = self.ipv4.parse::<Ipv4Addr>() else {
            return format!("{}/{}", self.ipv4, self.prefix_len);
        };
        let mask: u32 = if self.prefix_len == 0 {
            0
        } else {
            !0u32 << (32 - self.prefix_len.min(32))
        };
        let net = Ipv4Addr::from(u32::from(ip) & mask);
        format!("{}/{}", net, self.prefix_len)
    }

    /// Returns dotted netmask (e.g. "255.255.255.0") for webOS / Tizen manual network setup.
    pub fn subnet_mask(&self) -> String {
        let mask: u32 = if self.prefix_len == 0 {
            0
        } else {
            !0u32 << (32 - self.prefix_len.min(32))
        };
        Ipv4Addr::from(mask).to_string()
    }

    /// Suggests a safe static IP for the Smart TV in the same subnet (e.g. x.x.x.240).
    pub fn suggested_tv_ip(&self) -> String {
        let Ok(ip) = self.ipv4.parse::<Ipv4Addr>() else {
            return "192.168.1.240".to_string();
        };
        let [a, b, c, d] = ip.octets();
        let tv_last = if d == 240 { 241 } else { 240 };
        format!("{a}.{b}.{c}.{tv_last}")
    }
}

/// Heuristic classifier for VPN tunnel interfaces across Linux, macOS, Windows, and Android.
pub fn is_vpn_interface_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    const VPN_PREFIXES: &[&str] = &[
        "tun",
        "tap",
        "wg",
        "utun",
        "ppp",
        "tailscale",
        "singbox",
        "sing-box",
        "xray",
        "v2ray",
        "nekoray",
        "mihomo",
        "clash",
        "amnezia",
        "awg",
        "proton",
        "mullvad",
        "nordlynx",
        "cloudflare",
        "warp",
        "wintun",
        "wireguard",
        "openvpn",
    ];
    VPN_PREFIXES
        .iter()
        .any(|p| lower.starts_with(p) || lower.contains(p))
}

/// Ignore loopback, docker/container bridges, and virtual hypervisor interfaces.
pub fn is_ignored_interface(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower == "lo"
        || lower == "lo0"
        || lower.starts_with("docker")
        || lower.starts_with("br-")
        || lower.starts_with("veth")
        || lower.starts_with("virbr")
        || lower.starts_with("podman")
        || lower.starts_with("vmnet")
        || lower.starts_with("vboxnet")
        || lower.starts_with("awdl")
        || lower.starts_with("llw")
        || lower.starts_with("bridge")
}

#[derive(Clone, Debug)]
pub struct TvSetupHint {
    pub tv_ip: String,
    pub subnet_mask: String,
    pub gateway_ip: String,
    pub dns_primary: String,
}

impl TvSetupHint {
    pub fn from_lan(lan: Option<&NetInterface>, dns: &str) -> Self {
        match lan {
            Some(iface) => Self {
                tv_ip: iface.suggested_tv_ip(),
                subnet_mask: iface.subnet_mask(),
                gateway_ip: iface.ipv4.clone(),
                dns_primary: dns.to_string(),
            },
            None => Self {
                tv_ip: "192.168.1.240".to_string(),
                subnet_mask: "255.255.255.0".to_string(),
                gateway_ip: "—".to_string(),
                dns_primary: dns.to_string(),
            },
        }
    }
}
