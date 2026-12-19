use std::process::Command;

use crate::network::{InterfaceKind, NetInterface, is_ignored_interface, is_vpn_interface_name};
use crate::platform::{GatewayConfig, PlatformCapabilities};

pub fn capabilities() -> PlatformCapabilities {
    PlatformCapabilities {
        os_name: "macOS",
        requires_root: true,
        has_privilege_helper: true,
        note: "Использует sysctl net.inet.ip.forwarding=1 + изолированный pfctl anchor com.g8way.",
    }
}

pub fn is_forwarding_enabled() -> bool {
    Command::new("sysctl")
        .args(["-n", "net.inet.ip.forwarding"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "1")
        .unwrap_or(false)
}

pub fn discover_interfaces() -> Vec<NetInterface> {
    let output = match Command::new("ifconfig").output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).to_string(),
        _ => return Vec::new(),
    };

    let mut result = Vec::new();
    let mut current_name = String::new();

    for line in output.lines() {
        if !line.starts_with('	') && !line.starts_with(' ') {
            if let Some((name, _)) = line.split_once(':') {
                current_name = name.trim().to_string();
            }
            continue;
        }
        let trimmed = line.trim();
        if !trimmed.starts_with("inet ") || current_name.is_empty() || is_ignored_interface(&current_name) {
            continue;
        }
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() < 2 {
            continue;
        }
        let ipv4 = parts[1].to_string();
        let prefix_len = parts
            .iter()
            .position(|&p| p == "netmask")
            .and_then(|idx| parts.get(idx + 1))
            .and_then(|hex| u32::from_str_radix(hex.trim_start_matches("0x"), 16).ok())
            .map(|mask| mask.count_ones() as u8)
            .unwrap_or(24);

        let kind = if is_vpn_interface_name(&current_name) {
            InterfaceKind::Vpn
        } else {
            InterfaceKind::Lan
        };

        result.push(NetInterface {
            name: current_name.clone(),
            ipv4,
            prefix_len,
            kind,
        });
    }
    result
}

fn run_admin_shell(shell_cmd: &str) -> Result<String, String> {
    let escaped = shell_cmd.replace('\', "\\").replace('"', "\"");
    let osa = format!("do shell script "{escaped}" with administrator privileges");
    let output = Command::new("osascript").args(["-e", &osa]).output();
    match output {
        Ok(o) if o.status.success() => Ok(String::from_utf8_lossy(&o.stdout).trim().to_string()),
        Ok(o) => Err(format!(
            "Ошибка macOS authorization: {}",
            String::from_utf8_lossy(&o.stderr).trim()
        )),
        Err(e) => Err(format!("Не удалось вызвать osascript: {e}")),
    }
}

pub fn enable_gateway(cfg: &GatewayConfig) -> Result<String, String> {
    let vpn = &cfg.vpn_iface.name;
    let subnet = cfg.lan_iface.subnet_cidr();
    let script = format!(
        "sysctl -w net.inet.ip.forwarding=1 &&          printf 'nat on {vpn} from {subnet} to any -> ({vpn})\npass from {subnet} to any keep state\n' | pfctl -a com.g8way -f - &&          (pfctl -E 2>/dev/null || true)"
    );
    run_admin_shell(&script)?;
    Ok(format!(
        "Шлюз активирован (macOS pf anchor com.g8way): {} -> {}",
        cfg.lan_iface.name, vpn
    ))
}

pub fn disable_gateway(_cfg: &GatewayConfig) -> Result<String, String> {
    let script = "pfctl -a com.g8way -F all 2>/dev/null || true; sysctl -w net.inet.ip.forwarding=0";
    run_admin_shell(script)?;
    Ok("Шлюз остановлен, pf anchor com.g8way очищен.".to_string())
}
