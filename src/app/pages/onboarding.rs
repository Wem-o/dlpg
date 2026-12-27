use std::sync::Arc;

use iced::{Alignment, Length, Task, Theme, border::rounded, widget::{button, button::Status, column, container, row, space, text}};
use reqwest::Response;

use crate::app::{Message, Model, pages::{Page, onboarding::Step::Error}};

static YTDLP_RELEASE: &'static str = "2026.12.12";

// We have to allow this because only 1 architecture will
// be available at for one compilation target.
#[allow(dead_code)]
enum Arch {
    X64,
    X86,
    /// Aarch 64 and arm64 is the same thing!
    Arm64,
    /// Yt-dlp doesn't specify that what arch of macos it supports
    /// so my best guess is that i don't give a fuck.
    Macos,
    
    // Maybe TODO: Armv7i could be here as yt-dlp for linux has a build for it, tho
    // detecting it would be too much work (rust only provides arm or arm64 
    // cfg target_arch despite the fact that 4832574 arm versions exist)
    // and realistically 3 (THREE) people use armv7i, and none of them are using 
    // this schizo ass program. Who am I talking to again?
}
impl Arch {
    pub fn try_get_arch() -> Option<Self> {
        #[cfg(target_os = "macos")]
        return Some(Self::Macos);
        
        #[cfg(target_arch = "x86_64")]
        return Some(Self::X64);

        #[cfg(target_arch = "x86")]
        return Some(Self::X86);

        #[cfg(target_arch = "aarch64")]
        return Some(Self::Arm64);

        // This is reachable if the rest doesn't already 
        // trigger
        #[allow(unreachable_code)]
        None
    }
    
    pub fn get_release_name(&self, os: &str) -> Result<String, String> {
        Ok(match (self, os) {
            (Self::X64, "linux") => "linux",
            (Self::Arm64, "linux") => "linux_aarch64",
            (_, "linux") => return Err("Linux with your architecture (x86 aka 32 bit) is not supported!".into()),

            (Self::Macos, "macos") => "macos",

            (Self::X64, "win") => "win",
            (Self::X86, "win") => "win_x86",
            (Self::Arm64, "win") => "win_arm64",
            _ => return Err("Windows with your architecture is not supported!".into())
        }.into())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    Welcome,
    DownloadConfirmation,
    Download,
    Test,
    Error(String)
}
impl Step {
    pub fn next(&self) -> Option<Self> {
        match self {
            Self::Welcome => Some(Self::DownloadConfirmation),
            Self::DownloadConfirmation => Some(Self::Download),
            Self::Download => Some(Self::Test),
            Self::Test => None,
            Error(_) => None
        }
    }
}

#[derive(Debug, Clone)]
pub enum OnboardingMsg {
    Next,
    Quit,
    StartDownload,
    DownloadResponse(Arc<Result<Response, reqwest::Error>>)
}

pub struct Onboarding {
    step: Step
}

impl Onboarding {
    pub fn new() -> Self {
        Self {
            step: Step::Welcome
        }
    }
}

pub fn button_style(theme: &Theme, status: Status) -> iced::widget::button::Style {
    iced::widget::button::Style {
        border: rounded(4),
        background: Some(match status {
            Status::Active => theme.extended_palette().primary.base.color,
            Status::Hovered | Status::Pressed => theme.extended_palette().primary.strong.color,
            Status::Disabled => theme.extended_palette().primary.weak.color
        }.into()),
        ..Default::default()
    }
}

impl Page for Onboarding {
    fn view(&self, _model: &Model) -> iced::Element<'_, crate::app::Message> {
        let ui = container(match &self.step {
            Step::Welcome => column![
                text("Welcome to dlpg!").size(50).align_x(Alignment::Center),
                text("Before you can start using dlpg we need to set up some stuff. \
                    Please don't close the window while this setup wizard is running \
                    otherwise you might upset it! (You don't want to upset a wizard do you?)"),
                row![
                    space().width(Length::Fill),
                    button("Next")
                        .style(button_style)
                        .on_press(Message::OnboardingMsg(OnboardingMsg::Next))
                ]
            ]
            .spacing(5)
            .width(Length::Fill),
            
            Step::DownloadConfirmation => column![
                text("Download shenanigance...").size(50).align_x(Alignment::Center),
                text("The mighty wizard needs to install additional data \
                    (yt-dlp from github releases). Do you allow it?"),
                row![
                    button("Quit")
                        .style(button_style)
                        .on_press(Message::OnboardingMsg(OnboardingMsg::Quit)),
                    space().width(Length::Fill),
                    button("Sure!")
                        .style(button_style)
                        .on_press(Message::OnboardingMsg(OnboardingMsg::Next))
                ]
            ].spacing(5).width(Length::Fill),
            
            Step::Download => column![
                text("The wizards are getting your stuff ready").size(50).align_x(Alignment::Center),
                text(">INSERT COOL ASS LOADING BAR OR SMTH<"),
            ].spacing(5).width(Length::Fill),
            
            Step::Error(reason) => column![
                text("AAAAAAGH").size(50).align_x(Alignment::Center),
                text(format!("An error occured: {reason}")),
                row![
                    space().width(Length::Fill),
                    button("Quit")
                        .style(button_style)
                        .on_press(Message::OnboardingMsg(OnboardingMsg::Quit)),
                ]
            ].spacing(5).width(Length::Fill),
            _ => panic!("Mewo")
        })
        .padding(5)
        .style(|theme: &Theme| iced::widget::container::Style {
            background: Some(theme.extended_palette().background.stronger.color.into()),
            border: rounded(8),
            ..Default::default()
        });

        // Centering shit is still easier than css
        column![
            space().height(Length::Fill),
            row![
                space().width(Length::FillPortion(1)) ,
                ui.width(Length::FillPortion(4)),
                space().width(Length::FillPortion(1)) ,
            ],
            space().height(Length::Fill),
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .into()
    }
    
    fn update(&mut self, msg: Message) -> Task<crate::app::Message> {
        match msg {
            Message::OnboardingMsg(OnboardingMsg::Next) => {
                let next = self.step.next();
                match next {
                    Some(next) => {
                        let previous = self.step.clone();
                        
                        self.step = next;
                        if self.step == Step::Download && previous == Step::DownloadConfirmation {
                            return Task::done(Message::OnboardingMsg(OnboardingMsg::StartDownload));
                        }
                    }
                    None => panic!("Finished onboarding!")
                }
            },
            Message::OnboardingMsg(OnboardingMsg::Quit) => std::process::exit(0),
            Message::OnboardingMsg(OnboardingMsg::StartDownload) => {
                let os = if cfg!(target_os = "windows") {"win"} 
                    else if cfg!(target_os = "macos") {"macos"}
                    else if cfg!(target_os = "linux") {"linux"}
                    else {
                        self.step = Error("Operating system is not supported!".into()); 
                        return Task::none()
                    }
                ;

                let arch = match Arch::try_get_arch() {
                    Some(arch) => arch,
                    None => {
                        self.step = Error("System architecture is not supported!".into()); 
                        return Task::none()
                    }
                };

                let release_name = match arch.get_release_name(os) {
                    Ok(v) => v,
                    Err(e) => {
                        self.step = Error(e); 
                        return Task::none()
                    }
                };

                let url = format!("https://www.github.com/yt-dlp/yt-dlp/releases/tag/{YTDLP_RELEASE}/yt-dlp_{release_name}.zip");

                return Task::perform(async move {
                    let client = reqwest::Client::new();
                    client
                        .get(url)
                        .send()
                        .await
                }, 
                |response| Message::OnboardingMsg(OnboardingMsg::DownloadResponse(Arc::new(response))));
            }
            Message::OnboardingMsg(OnboardingMsg::DownloadResponse(response)) => {
                match &*response {
                    Err(e) => {
                        dbg!(&e);
                        self.step = Error(format!(
                            "The wizards have failed the glorius battle: failed to download yt-dlp. ({e}))"
                        ))
                    },
                    Ok(response) => {
                        if !response.status().is_success() {
                            self.step = Error(format!(
                                "The wizards have failed the glorius battle: failed to download yt-dlp. (non 200 response code!))"
                            ))
                        } 
                        
                        println!("Got response with code 200!")
                    }
                };
            }
            _ => panic!("Invalid message passed to Onboarding!")
        }
        
        Task::none()
    }
}