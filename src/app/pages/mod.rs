use enum_dispatch::enum_dispatch;
use iced::{Element, Task};

use crate::app::{Message, Model};

mod onboarding;
pub use onboarding::{Onboarding, OnboardingMsg};

/// A page is a fullscreen page that's shown at some point of the app
#[enum_dispatch]
pub trait Page : Sized {
    fn view(&self, model: &Model) -> Element<'_, Message>;

    fn update(&mut self, msg: Message) -> Task<Message>;
}

#[enum_dispatch(Page)]
pub enum Pages {
    Onboarding
}