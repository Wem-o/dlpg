use std::{fs::DirBuilder, time::Duration};

use directories::ProjectDirs;
use iced::{Element, Subscription, Task, Theme};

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
        let basedir = ProjectDirs::from("", "", "dlpg").expect("Failed to get the base directories! \
            Make sure that the current user has a HOME (linux, macos) / prefered \
            directory (windows)!");

        let datadir = basedir.data_dir().to_owned();
        DirBuilder::new().recursive(true).create(&datadir).expect("Failed to create base directory!");
        
        Self {
            theme,
            page: Pages::from(Onboarding::new(datadir)),
            basedir
        }
    }
    
    pub fn view(&self) -> Element<'_, Message> {
        self.page.view(self)
    }
    
    pub fn update(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::Redraw => {Task::none()},
            Message::OnboardingMsg(_) => self.page.update(msg)
        }
    }

    pub fn subscription(_state: &Model) -> Subscription<Message> {
        if true {iced::time::every(Duration::from_millis(20)).map(|_| Message::Redraw)}
        else {Subscription::none()}
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    Redraw,
    OnboardingMsg(OnboardingMsg)
}