use std::process::Command;

use crate::network::{InterfaceKind, NetInterface, is_ignored_interface, is_vpn_interface_name};
use crate::platform::{GatewayConfig, PlatformCapabilities};

pub fn capabilities() -> PlatformCapabilities {
    PlatformCapabilities {
        os_name: "Windows",
        requires_root: true,
        has_privilege_helper: true,
        note: "Использует Set-NetIPInterface -Forwarding Enabled + NetNat (UAC запрос прав администратора).",
    }
}

pub fn is_forwarding_enabled() -> bool {
    let ps = "(Get-NetNat -Name 'G8WayNAT' -ErrorAction SilentlyContinue) -ne $null";
    Command::new("powershell")
        .args(["-NoProfile", "-Command", ps])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().eq_ignore_ascii_case("True"))
        .unwrap_or(false)
}

pub fn discover_interfaces() -> Vec<NetInterface> {
    let ps = r#"Get-NetIPAddress -AddressFamily IPv4 | Where-Object { $_.IPAddress -ne '127.0.0.1' -and $_.PrefixOrigin -ne 'WellKnown' } | ForEach-Object { "$($_.InterfaceAlias)|$($_.IPAddress)|$($_.PrefixLength)" }"#;
    let output = match Command::new("powershell")
        .args(["-NoProfile", "-Command", ps])
        .output()
    {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).to_string(),
        _ => return Vec::new(),
    };

    let mut result = Vec::new();
    for line in output.lines() {
        let parts: Vec<&str> = line.trim().split('|').collect();
        if parts.len() != 3 {
            continue;
        }
        let name = parts[0].trim().to_string();
        if name.is_empty() || is_ignored_interface(&name) {
            continue;
        }
        let ipv4 = parts[1].trim().to_string();
        let prefix_len = parts[2].trim().parse::<u8>().unwrap_or(24);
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

fn run_elevated_powershell(ps_script: &str) -> Result<String, String> {
    let escaped = ps_script.replace(''', "''");
    let launch = format!(
        "Start-Process powershell -Verb RunAs -Wait -WindowStyle Hidden -ArgumentList '-NoProfile -ExecutionPolicy Bypass -Command "{escaped}"'"
    );
    let output = Command::new("powershell")
        .args(["-NoProfile", "-Command", &launch])
        .output();

    match output {
        Ok(o) if o.status.success() => Ok("Команда выполнена с правами администратора.".to_string()),
        Ok(o) => Err(format!(
            "UAC отменён или ошибка PowerShell: {}",
            String::from_utf8_lossy(&o.stderr).trim()
        )),
        Err(e) => Err(format!("Не удалось запустить PowerShell: {e}")),
    }
}

pub fn enable_gateway(cfg: &GatewayConfig) -> Result<String, String> {
    let lan = cfg.lan_iface.name.replace(''', "''");
    let vpn = cfg.vpn_iface.name.replace(''', "''");
    let subnet = cfg.lan_iface.subnet_cidr();

    let script = format!(
        r#"
Set-NetIPInterface -InterfaceAlias '{lan}' -Forwarding Enabled -ErrorAction Stop;
Set-NetIPInterface -InterfaceAlias '{vpn}' -Forwarding Enabled -ErrorAction Stop;
if (Get-NetNat -Name 'G8WayNAT' -ErrorAction SilentlyContinue) {{ Remove-NetNat -Name 'G8WayNAT' -Confirm:$false }};
New-NetNat -Name 'G8WayNAT' -InternalIPInterfaceAddressPrefix '{subnet}' -ErrorAction Stop;
"#
    );

    run_elevated_powershell(&script)?;
    Ok(format!(
        "Шлюз активирован (Windows NetNat): {} -> {}",
        cfg.lan_iface.name, cfg.vpn_iface.name
    ))
}

pub fn disable_gateway(cfg: &GatewayConfig) -> Result<String, String> {
    let lan = cfg.lan_iface.name.replace(''', "''");
    let vpn = cfg.vpn_iface.name.replace(''', "''");
    let script = format!(
        r#"
if (Get-NetNat -Name 'G8WayNAT' -ErrorAction SilentlyContinue) {{ Remove-NetNat -Name 'G8WayNAT' -Confirm:$false }};
Set-NetIPInterface -InterfaceAlias '{lan}' -Forwarding Disabled -ErrorAction SilentlyContinue;
Set-NetIPInterface -InterfaceAlias '{vpn}' -Forwarding Disabled -ErrorAction SilentlyContinue;
"#
    );

    run_elevated_powershell(&script)?;
    Ok("Шлюз остановлен, G8WayNAT удалён.".to_string())
}
