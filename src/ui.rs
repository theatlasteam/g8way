use rune::tok::type_;
use rune::{Cx, El, Tx, col, row, text};
use rune_kit::{
    Badge, BadgeVariant, Button, ControlSize, ButtonVariant, Callout, Card, DescriptionList,
    Divider, Kit, SegmentedControl, Switch,
};

use crate::network::{InterfaceKind, NetInterface, TvSetupHint};
use crate::platform::{self, GatewayConfig, PlatformCapabilities};

pub struct G8WayState {
    pub tab: usize,    // 0 = Шлюз, 1 = Настройка ТВ
    pub tv_os: usize,  // 0 = LG webOS, 1 = Samsung Tizen
    pub active: bool,
    pub clamp_mss: bool,
    pub caps: PlatformCapabilities,
    pub lan_list: Vec<NetInterface>,
    pub vpn_list: Vec<NetInterface>,
    pub selected_lan: usize,
    pub selected_vpn: usize,
    pub dns_choice: usize,
    pub status_message: String,
    pub is_error: bool,
}

const DNS_PRESETS: &[(&str, &str)] = &[
    ("1.1.1.1", "Cloudflare"),
    ("8.8.8.8", "Google"),
    ("9.9.9.9", "Quad9"),
];

impl G8WayState {
    pub fn init() -> Self {
        let caps = platform::capabilities();
        let active = platform::is_forwarding_enabled();
        let mut state = Self {
            tab: 0,
            tv_os: 0,
            active,
            clamp_mss: true,
            caps,
            lan_list: Vec::new(),
            vpn_list: Vec::new(),
            selected_lan: 0,
            selected_vpn: 0,
            dns_choice: 0,
            status_message: "Включите VPN на этом устройстве и активируйте шлюз.".to_string(),
            is_error: false,
        };
        state.refresh_interfaces();
        state
    }

    pub fn apply_demo_idle(&mut self) {
        self.tab = 0;
        self.lan_list = vec![NetInterface {
            name: "enp4s0".to_string(),
            ipv4: "192.168.1.50".to_string(),
            prefix_len: 24,
            kind: InterfaceKind::Lan,
        }];
        self.vpn_list = vec![NetInterface {
            name: "wg0".to_string(),
            ipv4: "10.66.66.2".to_string(),
            prefix_len: 32,
            kind: InterfaceKind::Vpn,
        }];
        self.selected_lan = 0;
        self.selected_vpn = 0;
        self.active = false;
        self.is_error = false;
        self.status_message = "VPN-интерфейс wg0 найден. Можно запускать шлюз.".to_string();
    }

    pub fn apply_demo_active(&mut self) {
        self.apply_demo_idle();
        self.active = true;
        self.status_message = "Маршрутизация enp4s0 → wg0 активна (nftables + MSS clamping).".to_string();
    }

    pub fn apply_demo_tv(&mut self) {
        self.apply_demo_active();
        self.tab = 1;
        self.tv_os = 0;
    }

    pub fn refresh_interfaces(&mut self) {
        let all = platform::discover_interfaces();
        self.lan_list = all
            .iter()
            .filter(|i| i.kind == InterfaceKind::Lan)
            .cloned()
            .collect();
        self.vpn_list = all
            .iter()
            .filter(|i| i.kind == InterfaceKind::Vpn)
            .cloned()
            .collect();

        if self.selected_lan >= self.lan_list.len() {
            self.selected_lan = 0;
        }
        if self.selected_vpn >= self.vpn_list.len() {
            self.selected_vpn = 0;
        }

        if self.vpn_list.is_empty() {
            self.status_message =
                "Активный VPN (tun/wg/utun) не найден. Запустите VPN-клиент и нажмите «Обновить»."
                    .to_string();
            self.is_error = false;
        } else if self.lan_list.is_empty() {
            self.status_message = "Локальный LAN/Wi-Fi интерфейс не обнаружен.".to_string();
            self.is_error = true;
        }
    }

    fn current_config(&self) -> Option<GatewayConfig> {
        let lan = self.lan_list.get(self.selected_lan)?.clone();
        let vpn = self.vpn_list.get(self.selected_vpn)?.clone();
        Some(GatewayConfig {
            lan_iface: lan,
            vpn_iface: vpn,
            clamp_mss: self.clamp_mss,
        })
    }

    pub fn toggle_gateway(&mut self) {
        let Some(cfg) = self.current_config() else {
            self.is_error = true;
            self.status_message =
                "Нужны оба интерфейса: локальная сеть (LAN/Wi-Fi) и активный VPN.".to_string();
            return;
        };

        if self.active {
            match platform::disable_gateway(&cfg) {
                Ok(msg) => {
                    self.active = false;
                    self.is_error = false;
                    self.status_message = msg;
                }
                Err(err) => {
                    self.is_error = true;
                    self.status_message = err;
                }
            }
        } else {
            match platform::enable_gateway(&cfg) {
                Ok(msg) => {
                    self.active = true;
                    self.is_error = false;
                    self.status_message = msg;
                }
                Err(err) => {
                    self.is_error = true;
                    self.status_message = err;
                }
            }
        }
    }
}

pub fn view(s: &G8WayState, cx: &mut Cx<G8WayState>) -> El {
    let dark = cx.system_dark();
    let k = Kit::neutral(dark);
    let [top, right, bottom, left] = cx.safe_area();
    let bottom = bottom.max(cx.keyboard_inset());

    let (dns_ip, _) = DNS_PRESETS[s.dns_choice % DNS_PRESETS.len()];
    let tv = TvSetupHint::from_lan(s.lan_list.get(s.selected_lan), dns_ip);

    // Top bar
    let status_badge = if s.active {
        Badge::new("АКТИВЕН")
            .variant(BadgeVariant::Success)
            .high_contrast()
            .build(&k)
    } else {
        Badge::new("ВЫКЛЮЧЕН")
            .variant(BadgeVariant::Neutral)
            .build(&k)
    };

    let os_badge = Badge::new(s.caps.os_name)
        .variant(BadgeVariant::Subtle)
        .mono()
        .build(&k);

    let header = row()
        .w_full()
        .gap(10.0)
        .child(
            col()
                .grow(1.0)
                .gap(4.0)
                .child(
                    row()
                        .gap(8.0)
                        .child(text("G8Way").font(type_::TITLE).color(k.c.text_base))
                        .child(status_badge),
                )
                .child(
                    text("Раздача VPN через «Шлюз» для Smart TV")
                        .font(k.ty.small)
                        .color(k.c.text_muted),
                ),
        )
        .child(
            row()
                .gap(6.0)
                .child(os_badge)
                .child(
                    Button::new("Обновить")
                        .variant(ButtonVariant::Outline)
                        .control_size(ControlSize::Regular)
                        .on_press(|s: &mut G8WayState| s.refresh_interfaces())
                        .build(&k)
                        .key("refresh-btn"),
                ),
        );

    // Top navigation tabs
    let nav = SegmentedControl::new(&["Шлюз", "Настройка ТВ"], Some(s.tab))
        .as_tabs()
        .on_pick(|s: &mut G8WayState, idx: usize, _: &mut Tx| s.tab = idx)
        .build(&k)
        .key("main-tabs")
        .w_full();

    let body = if s.tab == 0 {
        view_gateway_tab(s, &k, &tv)
    } else {
        view_tv_tab(s, &k, &tv)
    };

    col()
        .w_full()
        .h_full()
        .pt(top.max(18.0))
        .pr(right.max(18.0))
        .pb(bottom.max(18.0))
        .pl(left.max(18.0))
        .gap(14.0)
        .fill(k.c.page)
        .child(header)
        .child(nav)
        .child(body)
}

fn view_gateway_tab(s: &G8WayState, k: &Kit, tv: &TvSetupHint) -> El {
    let lan_short = s
        .lan_list
        .get(s.selected_lan)
        .map(|i| format!("{} · {}", i.name, i.ipv4))
        .unwrap_or_else(|| "LAN не найден".to_string());

    let vpn_short = s
        .vpn_list
        .get(s.selected_vpn)
        .map(|i| format!("{} · {}", i.name, i.ipv4))
        .unwrap_or_else(|| "VPN не активен".to_string());

    // Visual traffic flow strip: Smart TV -> This PC (Gateway) -> VPN
    let flow_strip = row()
        .w_full()
        .gap(6.0)
        .child(
            Badge::new("Smart TV")
                .variant(BadgeVariant::Subtle)
                .build(k),
        )
        .child(text("→").font(k.ty.small).color(k.c.text_faint))
        .child(
            Badge::new(&tv.gateway_ip)
                .variant(if s.active {
                    BadgeVariant::Accent
                } else {
                    BadgeVariant::Neutral
                })
                .mono()
                .build(k),
        )
        .child(text("→").font(k.ty.small).color(k.c.text_faint))
        .child(
            Badge::new(
                s.vpn_list
                    .get(s.selected_vpn)
                    .map(|i| i.name.as_str())
                    .unwrap_or("VPN"),
            )
            .variant(if s.active {
                BadgeVariant::Success
            } else {
                BadgeVariant::Warning
            })
            .mono()
            .build(k),
        );

    let cta = Button::new(if s.active {
        "Остановить VPN-шлюз"
    } else {
        "Включить VPN-шлюз"
    })
    .variant(if s.active {
        ButtonVariant::Danger
    } else {
        ButtonVariant::Submit
    })
    .control_size(ControlSize::Large)
    .on_press(|s: &mut G8WayState| s.toggle_gateway())
    .build(k)
    .key("gw-action-btn")
    .w_full();

    let hero_card = Card::new()
        .title(
            if s.active {
                "Шлюз раздаёт VPN"
            } else {
                "Готов к раздаче VPN"
            },
            None,
        )
        .description(if s.active {
            "Трафик с телевизора идёт через ваш VPN-туннель."
        } else {
            "Включает IP forwarding и NAT на этом устройстве одной кнопкой."
        })
        .child(flow_strip)
        .child(cta)
        .build(k)
        .w_full();

    // Quick Gateway IP callout
    let callout = if s.is_error {
        Callout::danger()
            .title("Не удалось переключить шлюз")
            .description(&s.status_message)
            .build(k)
    } else if s.active {
        Callout::success()
            .title(format!("Шлюз для ТВ: {}", tv.gateway_ip))
            .description(format!(
                "Впишите этот IP в поле «Шлюз» на ТВ и DNS {}.",
                tv.dns_primary
            ))
            .action(
                Button::new("Инструкция ТВ →")
                    .variant(ButtonVariant::Ghost)
                    .control_size(ControlSize::Regular)
                    .on_press(|s: &mut G8WayState| s.tab = 1)
                    .build(k)
                    .key("open-tv-guide"),
            )
            .build(k)
    } else {
        Callout::info()
            .title("Как подключить телевизор")
            .description(&s.status_message)
            .action(
                Button::new("Что вписать на ТВ →")
                    .variant(ButtonVariant::Ghost)
                    .control_size(ControlSize::Regular)
                    .on_press(|s: &mut G8WayState| s.tab = 1)
                    .build(k)
                    .key("open-tv-guide"),
            )
            .build(k)
    };

    // Interfaces & routing settings card
    let lan_row = row()
        .w_full()
        .gap(8.0)
        .child(
            col()
                .grow(1.0)
                .gap(2.0)
                .child(text("Локальная сеть (LAN / Wi-Fi)").font(k.ty.small).color(k.c.text_muted))
                .child(text(lan_short).font(k.ty.mono).color(k.c.text_base)),
        )
        .child(
            Button::new("Сменить")
                .variant(ButtonVariant::Outline)
                .control_size(ControlSize::Regular)
                .on_press(|s: &mut G8WayState| {
                    if !s.lan_list.is_empty() {
                        s.selected_lan = (s.selected_lan + 1) % s.lan_list.len();
                    }
                })
                .build(k)
                .key("pick-lan"),
        );

    let vpn_row = row()
        .w_full()
        .gap(8.0)
        .child(
            col()
                .grow(1.0)
                .gap(2.0)
                .child(text("Активный VPN-туннель").font(k.ty.small).color(k.c.text_muted))
                .child(text(vpn_short).font(k.ty.mono).color(k.c.text_base)),
        )
        .child(
            Button::new("Сменить")
                .variant(ButtonVariant::Outline)
                .control_size(ControlSize::Regular)
                .on_press(|s: &mut G8WayState| {
                    if !s.vpn_list.is_empty() {
                        s.selected_vpn = (s.selected_vpn + 1) % s.vpn_list.len();
                    }
                })
                .build(k)
                .key("pick-vpn"),
        );

    let mss_switch = Switch::new(s.clamp_mss)
        .label("TCP MSS Clamping")
        .description("Убирает зависания YouTube и TLS при низком MTU туннеля")
        .on_toggle(|s: &mut G8WayState| s.clamp_mss = !s.clamp_mss)
        .build(k)
        .key("mss-switch");

    let routing_card = Card::new()
        .title("Интерфейсы и маршрутизация", None)
        .child(lan_row)
        .child(Divider::horizontal().build(k))
        .child(vpn_row)
        .child(Divider::horizontal().build(k))
        .child(mss_switch)
        .build(k)
        .w_full();

    col()
        .w_full()
        .gap(12.0)
        .child(hero_card)
        .child(callout)
        .child(routing_card)
}

fn view_tv_tab(s: &G8WayState, k: &Kit, tv: &TvSetupHint) -> El {
    let tv_picker = SegmentedControl::new(&["LG webOS", "Samsung Tizen"], Some(s.tv_os))
        .on_pick(|s: &mut G8WayState, idx: usize, _: &mut Tx| s.tv_os = idx)
        .build(k)
        .key("tv-os-picker")
        .w_full();

    let dns_picker = SegmentedControl::new(&["1.1.1.1", "8.8.8.8", "9.9.9.9"], Some(s.dns_choice))
        .on_pick(|s: &mut G8WayState, idx: usize, _: &mut Tx| s.dns_choice = idx)
        .build(k)
        .key("dns-picker")
        .w_full();

    let params_list = DescriptionList::new()
        .dividers(true)
        .label_width(145.0)
        .item_mono("IP-адрес ТВ", &tv.tv_ip)
        .item_mono("Маска подсети", &tv.subnet_mask)
        .item_el(
            "Шлюз (Gateway)",
            Badge::new(&tv.gateway_ip)
                .variant(BadgeVariant::Accent)
                .high_contrast()
                .mono()
                .build(k),
        )
        .item_mono("DNS-сервер", &tv.dns_primary)
        .build(k);

    let values_card = Card::new()
        .title("Параметры для ручного ввода на ТВ", None)
        .description("Переключите настройку IP на «Вручную» и впишите эти значения:")
        .child(params_list)
        .child(Divider::horizontal().build(k))
        .child(text("Быстрый выбор DNS:").font(k.ty.small).color(k.c.text_muted))
        .child(dns_picker)
        .build(k)
        .w_full();

    let (guide_title, steps) = if s.tv_os == 0 {
        (
            "Где найти на LG webOS",
            "1. Откройте Настройки → Все настройки → Сеть.\n\
             2. Выберите Подключение Wi-Fi (или Проводное) → Другие настройки сети.\n\
             3. Нажмите «Редактировать» и снимите галочку «Установить автоматически».\n\
             4. Впишите IP, маску, Шлюз и DNS сверху → нажмите «Подключить».",
        )
    } else {
        (
            "Где найти на Samsung Tizen",
            "1. Откройте Настройки → Общие → Сеть → Состояние сети.\n\
             2. Нажмите «Настройки IP» → выберите «Ввести вручную».\n\
             3. Впишите IP-адрес, маску подсети и Шлюз (Gateway) из карточки выше.\n\
             4. В «Настройках DNS» выберите «Ввести вручную» → укажите выбранный DNS.",
        )
    };

    let guide_card = Callout::info()
        .title(guide_title)
        .description(steps)
        .build(k);

    col()
        .w_full()
        .gap(12.0)
        .child(tv_picker)
        .child(values_card)
        .child(guide_card)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    #[test]
    fn renders_gateway_and_tv_tabs_with_rune_kit() {
        let env = Env {
            system_dark: true,
            scale: 2.0,
        };
        let mut state = G8WayState::init();
        state.apply_demo_active();
        let mut rt = Runtime::new(state, view, (460.0, 740.0), env);
        rt.frame(0.0);

        let (x, y) = rt.find("open-tv-guide").expect("open-tv-guide button mounted");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.tab, 1);
    }
}
