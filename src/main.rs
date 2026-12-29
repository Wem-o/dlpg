/// App contains all the Iced stuff, it draws the UI and runs the update loop
mod app;
use app::Model;

fn main() -> iced::Result {
    iced::application(
        || Model::new(iced::Theme::CatppuccinMacchiato), 
        Model::update, 
        Model::view
    )
    .font(include_bytes!("../fonts/NotoSans-VariableFont_wdth,wght.ttf"))
    .default_font(iced::Font { family: iced::font::Family::Name("Noto Sans"), ..Default::default() })
    .subscription(Model::subscription)
    .theme(|model: &Model| model.theme.clone())
    .run()
}
