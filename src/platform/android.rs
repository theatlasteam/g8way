use std::process::Command;

use crate::network::{InterfaceKind, NetInterface, is_ignored_interface, is_vpn_interface_name};
use crate::platform::{GatewayConfig, PlatformCapabilities};

pub fn capabilities() -> PlatformCapabilities {
    let has_su = Command::new("su")
        .args(["-c", "id -u"])
        .output()
        .map(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).trim() == "0")
        .unwrap_or(false);

    PlatformCapabilities {
        os_name: "Android",
        requires_root: true,
        has_privilege_helper: has_su,
        note: "Режим L3-шлюза на Android требует Root (su): включает ip_forward, iptables MASQUERADE и ip rule в таблицу tun0.",
    }
}

pub fn is_forwarding_enabled() -> bool {
    std::fs::read_to_string("/proc/sys/net/ipv4/ip_forward")
        .map(|s| s.trim() == "1")
        .unwrap_or(false)
}

pub fn discover_interfaces() -> Vec<NetInterface> {
    let output = match Command::new("ip").args(["-o", "-4", "addr", "show"]).output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).to_string(),
        _ => return Vec::new(),
    };

    let mut result = Vec::new();
    for line in output.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 4 {
            continue;
        }
        let name = parts[1].trim_end_matches(':').to_string();
        if is_ignored_interface(&name) {
            continue;
        }
        let Some(inet_idx) = parts.iter().position(|&p| p == "inet") else {
            continue;
        };
        let Some(cidr) = parts.get(inet_idx + 1) else {
            continue;
        };
        let mut split = cidr.split('/');
        let ipv4 = split.next().unwrap_or_default().to_string();
        let prefix_len = split
            .next()
            .and_then(|p| p.parse::<u8>().ok())
            .unwrap_or(24);
        let kind = if is_vpn_interface_name(&name) {
            InterfaceKind::Vpn
        } else {
            InterfaceKind::Lan
        };
        result.push(NetInterface {
            name,
            ipv4,
            prefix_len,
            kind,
        });
    }
    result
}

fn run_su(script: &str) -> Result<String, String> {
    let output = Command::new("su").args(["-c", script]).output();
    match output {
        Ok(o) if o.status.success() => Ok(String::from_utf8_lossy(&o.stdout).trim().to_string()),
        Ok(o) => Err(format!(
            "Требуется Root-доступ (Magisk / KernelSU): {}",
            String::from_utf8_lossy(&o.stderr).trim()
        )),
        Err(e) => Err(format!("su недоступен (устройство без Root): {e}")),
    }
}

pub fn enable_gateway(cfg: &GatewayConfig) -> Result<String, String> {
    let lan = &cfg.lan_iface.name;
    let vpn = &cfg.vpn_iface.name;
    let subnet = cfg.lan_iface.subnet_cidr();

    // Android uses per-interface policy routing tables; look up the VPN table dynamically.
    let script = format!(
        r#"set -e
sysctl -w net.ipv4.ip_forward=1 >/dev/null
VPN_TABLE=$(ip rule show | grep -E "oif {vpn}|lookup {vpn}" | awk '{{print $NF}}' | head -n 1)
if [ -z "$VPN_TABLE" ]; then VPN_TABLE="{vpn}"; fi
ip rule del from {subnet} lookup "$VPN_TABLE" pref 10500 2>/dev/null || true
ip rule add from {subnet} lookup "$VPN_TABLE" pref 10500
iptables -I FORWARD 1 -i {lan} -o {vpn} -j ACCEPT
iptables -I FORWARD 1 -i {vpn} -o {lan} -m state --state RELATED,ESTABLISHED -j ACCEPT
iptables -t nat -I POSTROUTING 1 -o {vpn} -j MASQUERADE
echo "Android Root-шлюз активирован: {lan} -> {vpn} (таблица $VPN_TABLE)""#
    );

    run_su(&script)
}

pub fn disable_gateway(cfg: &GatewayConfig) -> Result<String, String> {
    let lan = &cfg.lan_iface.name;
    let vpn = &cfg.vpn_iface.name;
    let subnet = cfg.lan_iface.subnet_cidr();

    let script = format!(
        r#"ip rule del from {subnet} pref 10500 2>/dev/null || true
iptables -D FORWARD -i {lan} -o {vpn} -j ACCEPT 2>/dev/null || true
iptables -D FORWARD -i {vpn} -o {lan} -m state --state RELATED,ESTABLISHED -j ACCEPT 2>/dev/null || true
iptables -t nat -D POSTROUTING -o {vpn} -j MASQUERADE 2>/dev/null || true
sysctl -w net.ipv4.ip_forward=0 >/dev/null
echo "Android-шлюз отключён.""#
    );

    run_su(&script)
}
