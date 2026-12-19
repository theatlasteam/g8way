pub mod network;
pub mod platform;
pub mod ui;

use rune::{App, AppSpec};

pub fn start() {
    App::new(AppSpec::<ui::G8WayState> {
        scenes: &[
            ("demo-idle", ui::G8WayState::apply_demo_idle),
            ("demo-active", ui::G8WayState::apply_demo_active),
            ("demo-tv", ui::G8WayState::apply_demo_tv),
        ],
        ..AppSpec::new(
            "G8Way — VPN Gateway",
            (460.0, 740.0),
            ui::G8WayState::init,
            ui::view,
        )
    })
    .run();
}

#[cfg(target_os = "android")]
rune::android_main!(start);
