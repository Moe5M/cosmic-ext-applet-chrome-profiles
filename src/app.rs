// SPDX-License-Identifier: GPL-3.0-only

//! The applet: a Chrome button in the panel whose menu opens new windows,
//! including "New Window in New Profile".

use crate::chrome::{self, Chrome, Profile};
use cosmic::{
    Element, Task, app,
    applet::{menu_button, padded_control},
    iced::{
        Alignment, Background, Border, Color, Length,
        platform_specific::shell::wayland::commands::popup::destroy_popup,
        widget::{column, container, mouse_area, row},
        window,
    },
    theme,
    widget::{divider, icon, text},
};

const ICON: &[u8] = include_bytes!("../data/icons/io.github.moe5m.CosmicExtAppletChromeProfiles.svg");

pub struct App {
    core: app::Core,
    popup: Option<window::Id>,
    chrome: Option<Chrome>,
    profiles: Vec<Profile>,
    /// Directory key of the profile Chrome used last, marked in the menu.
    last_used: Option<String>,
    /// Last launch error, shown at the bottom of the menu.
    error: Option<String>,
}

#[derive(Debug, Clone)]
pub enum Message {
    TogglePopup,
    CloseRequested(window::Id),
    NewWindow,
    Incognito,
    NewProfile,
    OpenProfile(String),
    Quit,
}

impl App {
    fn refresh(&mut self) {
        self.chrome = chrome::detect();
        self.profiles = self
            .chrome
            .as_ref()
            .map(|chrome| chrome.profiles())
            .unwrap_or_default();
        self.last_used = self.chrome.as_ref().and_then(|chrome| chrome.last_used());
    }

    fn close_popup(&mut self) -> app::Task<Message> {
        self.popup.take().map_or_else(Task::none, destroy_popup)
    }

    /// Runs a Chrome action and closes the menu.
    fn act(&mut self, action: impl FnOnce(&Chrome) -> Result<(), String>) -> app::Task<Message> {
        let result = match self.chrome.as_ref() {
            Some(chrome) => action(chrome),
            None => Err("Google Chrome was not found on this system.".to_owned()),
        };
        if let Err(err) = result {
            tracing::error!(?err, "chrome action failed");
            self.error = Some(err);
        }
        self.close_popup()
    }

    fn open_popup(&mut self) -> app::Task<Message> {
        self.error = None;
        self.refresh();
        cosmic::surface::surface_task(cosmic::surface::action::app_popup(
            |_| Default::default(),
            |app: &mut Self| {
                let new_id = window::Id::unique();
                app.popup.replace(new_id);
                app.core.applet.get_popup_settings(
                    app.core.main_window_id().expect("applet main window"),
                    new_id,
                    None,
                    None,
                    None,
                )
            },
            None,
        ))
    }

    fn profile_row(&self, profile: &Profile) -> Element<'_, Message> {
        let initial = profile
            .name
            .chars()
            .find(|c| !c.is_whitespace())
            .unwrap_or('?')
            .to_uppercase()
            .to_string();
        let fill = profile.color;

        let avatar = container(
            text::body(initial)
                .size(12)
                .class(theme::Text::Color(Color::WHITE)),
        )
            .width(Length::Fixed(24.0))
            .height(Length::Fixed(24.0))
            .center(Length::Fixed(24.0))
            .class(theme::Container::Custom(Box::new(move |theme| {
                let color: Color = match fill {
                    Some(argb) => Color::from_rgb8(
                        ((argb >> 16) & 0xff) as u8,
                        ((argb >> 8) & 0xff) as u8,
                        (argb & 0xff) as u8,
                    ),
                    None => theme.cosmic().accent_color().into(),
                };
                container::Style {
                    background: Some(Background::Color(color)),
                    border: Border {
                        radius: 12.0.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            })));

        let is_last_used = self.last_used.as_deref() == Some(profile.dir.as_str());
        let label = text::body(profile.name.clone()).width(Length::Fill);
        let mut row = row![avatar, label].spacing(8).align_y(Alignment::Center);
        if is_last_used {
            row = row.push(text::caption("Last used"));
        }

        menu_button(row)
            .on_press(Message::OpenProfile(profile.dir.clone()))
            .into()
    }
}

impl cosmic::Application for App {
    type Message = Message;
    type Executor = cosmic::SingleThreadExecutor;
    type Flags = ();
    const APP_ID: &'static str = crate::APP_ID;

    fn init(core: app::Core, _flags: Self::Flags) -> (Self, app::Task<Self::Message>) {
        let mut app = Self {
            core,
            popup: None,
            chrome: None,
            profiles: Vec::new(),
            last_used: None,
            error: None,
        };
        app.refresh();
        (app, Task::none())
    }

    fn core(&self) -> &app::Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut app::Core {
        &mut self.core
    }

    fn style(&self) -> Option<cosmic::iced::theme::Style> {
        Some(cosmic::applet::style())
    }

    fn update(&mut self, message: Self::Message) -> app::Task<Self::Message> {
        match message {
            Message::TogglePopup => {
                if let Some(popup) = self.popup.take() {
                    return destroy_popup(popup);
                }
                self.open_popup()
            }
            Message::CloseRequested(id) => {
                if Some(id) == self.popup {
                    self.popup = None;
                }
                Task::none()
            }
            Message::NewWindow => self.act(|chrome| chrome.launch(&[])),
            Message::Incognito => self.act(|chrome| chrome.launch(&["--incognito"])),
            Message::NewProfile => self.act(|chrome| chrome.open_new_profile()),
            Message::OpenProfile(dir) => self.act(|chrome| chrome.open_profile(&dir)),
            Message::Quit => self.act(|chrome| chrome.quit()),
        }
    }

    fn view(&self) -> Element<'_, Self::Message> {
        let button = self
            .core
            .applet
            .icon_button_from_handle(icon::from_svg_bytes(ICON))
            .on_press(Message::TogglePopup);

        self.core
            .applet
            .autosize_window(mouse_area(button).on_right_release(Message::TogglePopup))
            .into()
    }

    fn view_window(&self, _id: window::Id) -> Element<'_, Self::Message> {
        let spacing = theme::active().cosmic().spacing;

        let mut content = column![].padding([8, 0]);

        match &self.chrome {
            Some(_) => {
                content = content
                    .push(menu_button(text::body("New Window")).on_press(Message::NewWindow))
                    .push(
                        menu_button(text::body("New Incognito Window"))
                            .on_press(Message::Incognito),
                    )
                    .push(
                        menu_button(text::body("New Window in New Profile"))
                            .on_press(Message::NewProfile),
                    );

                content = content.push(
                    padded_control(divider::horizontal::default())
                        .padding([spacing.space_xxs, spacing.space_s]),
                );

                if self.profiles.is_empty() {
                    content = content.push(padded_control(
                        text::caption("No Chrome profiles found yet."),
                    ));
                } else {
                    content = content.push(padded_control(text::caption("Profiles")));
                    for profile in &self.profiles {
                        content = content.push(self.profile_row(profile));
                    }
                }

                content = content.push(
                    padded_control(divider::horizontal::default())
                        .padding([spacing.space_xxs, spacing.space_s]),
                );
                content = content.push(menu_button(text::body("Quit Chrome")).on_press(Message::Quit));
            }
            None => {
                content = content
                    .push(padded_control(text::body(
                        "Google Chrome was not found on this system.",
                    )))
                    .push(padded_control(text::caption(
                        "Install Google Chrome or Chromium, then reopen this menu.",
                    )));
            }
        }

        if let Some(error) = &self.error {
            content = content.push(padded_control(text::caption(error.as_str())));
        }

        self.core
            .applet
            .popup_container(container(content).padding(1).width(Length::Fill))
            .into()
    }

    fn on_close_requested(&self, id: window::Id) -> Option<Message> {
        Some(Message::CloseRequested(id))
    }
}
