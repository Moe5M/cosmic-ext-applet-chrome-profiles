// SPDX-License-Identifier: GPL-3.0-only

fn main() -> cosmic::iced::Result {
    tracing_subscriber::fmt::init();
    cosmic_ext_applet_chrome_profiles::run()
}
