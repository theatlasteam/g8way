use std::process::Command;

use crate::network::{InterfaceKind, NetInterface, is_ignored_interface, is_vpn_interface_name};
use crate::platform::{GatewayConfig, PlatformCapabilities};

pub fn capabilities() -> PlatformCapabilities {
    let has_pkexec = Command::new("which")
        .arg("pkexec")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    PlatformCapabilities {
        os_name: "Linux",
        requires_root: true,
        has_privilege_helper: has_pkexec,
        note: "Использует sysctl ip_forward + nftables (или iptables) с отдельной таблицей g8way и MSS clamping.",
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
        // Format: "2: eth0    inet 192.168.1.50/24 brd ... scope global eth0"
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

fn run_privileged_script(script: &str) -> Result<String, String> {
    let is_root = std::env::var("EUID")
        .map(|v| v == "0")
        .unwrap_or(false)
        || Command::new("id")
            .arg("-u")
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "0")
            .unwrap_or(false);

    let output = if is_root {
        Command::new("sh").args(["-c", script]).output()
    } else if Command::new("which")
        .arg("pkexec")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
    {
        Command::new("pkexec").args(["sh", "-c", script]).output()
    } else {
        Command::new("sudo").args(["-n", "sh", "-c", script]).output()
    };

    match output {
        Ok(o) if o.status.success() => Ok(String::from_utf8_lossy(&o.stdout).trim().to_string()),
        Ok(o) => Err(format!(
            "Ошибка применения правил (код {:?}): {}",
            o.status.code(),
            String::from_utf8_lossy(&o.stderr).trim()
        )),
        Err(e) => Err(format!("Не удалось запустить helper привилегий: {e}")),
    }
}

pub fn enable_gateway(cfg: &GatewayConfig) -> Result<String, String> {
    let lan = &cfg.lan_iface.name;
    let vpn = &cfg.vpn_iface.name;
    let mss_nft = if cfg.clamp_mss {
        "tcp flags syn tcp option maxseg size set rt mtu"
    } else {
        ""
    };
    let mss_ipt = if cfg.clamp_mss {
        format!(
            "iptables -t mangle -A G8WAY_MSS -o {vpn} -p tcp --tcp-flags SYN,RST SYN -j TCPMSS --clamp-mss-to-pmtu"
        )
    } else {
        String::new()
    };

    // Uses isolated nftables table `inet g8way` if nft is available, else isolated iptables chains.
    let script = format!(
        r#"set -e
sysctl -w net.ipv4.ip_forward=1 >/dev/null
if command -v nft >/dev/null 2>&1; then
    nft delete table inet g8way 2>/dev/null || true
    nft -f - <<'EOF'
table inet g8way {{
    chain forward {{
        type filter hook forward priority -10; policy accept;
        iifname "{lan}" oifname "{vpn}" {mss_nft} accept
        iifname "{vpn}" oifname "{lan}" ct state established,related accept
    }}
    chain postrouting {{
        type nat hook postrouting priority srcnat; policy accept;
        oifname "{vpn}" masquerade
    }}
}}
EOF
    echo "Шлюз активирован (nftables): {lan} -> {vpn}"
else
    iptables -N G8WAY_FWD 2>/dev/null || iptables -F G8WAY_FWD
    iptables -t nat -N G8WAY_NAT 2>/dev/null || iptables -t nat -F G8WAY_NAT
    iptables -t mangle -N G8WAY_MSS 2>/dev/null || iptables -t mangle -F G8WAY_MSS
    iptables -C FORWARD -j G8WAY_FWD 2>/dev/null || iptables -I FORWARD 1 -j G8WAY_FWD
    iptables -t nat -C POSTROUTING -j G8WAY_NAT 2>/dev/null || iptables -t nat -I POSTROUTING 1 -j G8WAY_NAT
    iptables -t mangle -C FORWARD -j G8WAY_MSS 2>/dev/null || iptables -t mangle -I FORWARD 1 -j G8WAY_MSS
    iptables -A G8WAY_FWD -i "{lan}" -o "{vpn}" -j ACCEPT
    iptables -A G8WAY_FWD -i "{vpn}" -o "{lan}" -m conntrack --ctstate RELATED,ESTABLISHED -j ACCEPT
    iptables -t nat -A G8WAY_NAT -o "{vpn}" -j MASQUERADE
    {mss_ipt}
    echo "Шлюз активирован (iptables): {lan} -> {vpn}"
fi"#
    );

    run_privileged_script(&script)
}

pub fn disable_gateway(_cfg: &GatewayConfig) -> Result<String, String> {
    let script = r#"set -e
if command -v nft >/dev/null 2>&1; then
    nft delete table inet g8way 2>/dev/null || true
fi
if command -v iptables >/dev/null 2>&1; then
    iptables -D FORWARD -j G8WAY_FWD 2>/dev/null || true
    iptables -F G8WAY_FWD 2>/dev/null || true
    iptables -X G8WAY_FWD 2>/dev/null || true
    iptables -t nat -D POSTROUTING -j G8WAY_NAT 2>/dev/null || true
    iptables -t nat -F G8WAY_NAT 2>/dev/null || true
    iptables -t nat -X G8WAY_NAT 2>/dev/null || true
    iptables -t mangle -D FORWARD -j G8WAY_MSS 2>/dev/null || true
    iptables -t mangle -F G8WAY_MSS 2>/dev/null || true
    iptables -t mangle -X G8WAY_MSS 2>/dev/null || true
fi
sysctl -w net.ipv4.ip_forward=0 >/dev/null
echo "Шлюз остановлен, системные правила очищены.""#;

    run_privileged_script(script)
}
