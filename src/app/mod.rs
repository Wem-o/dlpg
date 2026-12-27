use directories::ProjectDirs;
use iced::{Element, Task, Theme};

use crate::app::pages::{Onboarding, OnboardingMsg, Page, Pages};

mod pages;

pub struct Model {
    pub theme: Theme,
    /// The base of working directories or something
    basedir: ProjectDirs,
    page: Pages,
}

impl Model {    
    pub fn new(theme: Theme) -> Self {    
        Self {
            theme,
            page: Pages::from(Onboarding::new()),
            basedir: ProjectDirs::from("", "", "dlpg").expect("Failed to get the base directories! \
                Check if the current user has a HOME (linux, macos) / prefered \
                (windows) directory!")
        }
    }
    
    pub fn view(&self) -> Element<'_, Message> {
        self.page.view(self)
    }
    
    pub fn update(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::OnboardingMsg(_) => self.page.update(msg)
        }
    }
}

#[derive(Clone, Debug)]
pub enum Message {
    OnboardingMsg(OnboardingMsg)
}