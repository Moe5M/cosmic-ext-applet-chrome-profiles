// SPDX-License-Identifier: GPL-3.0-only

pub mod app;
pub mod chrome;

pub const APP_ID: &str = "io.github.moe5m.CosmicExtAppletChromeProfiles";

pub fn run() -> cosmic::iced::Result {
    cosmic::applet::run::<app::App>(())
}
