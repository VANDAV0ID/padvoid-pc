//! Takes the place of egui's text types, so that every text goes through the chosen language.

pub use crate::lang::tr;
use eframe::egui;

/// Plain text is translated. Text that already has a style was translated when it got it.
pub trait Words {
    fn words(self) -> egui::WidgetText;
}

impl Words for &str {
    fn words(self) -> egui::WidgetText {
        tr(self).into()
    }
}

impl Words for String {
    fn words(self) -> egui::WidgetText {
        tr(self).into()
    }
}

impl Words for &String {
    fn words(self) -> egui::WidgetText {
        tr(self).into()
    }
}

impl Words for egui::RichText {
    fn words(self) -> egui::WidgetText {
        self.into()
    }
}

impl Words for egui::text::LayoutJob {
    fn words(self) -> egui::WidgetText {
        self.into()
    }
}

pub struct RichText;

#[allow(clippy::new_ret_no_self)]
impl RichText {
    pub fn new(text: impl AsRef<str>) -> egui::RichText {
        egui::RichText::new(tr(text))
    }
}

pub struct Button;

#[allow(clippy::new_ret_no_self)]
impl Button {
    pub fn new(text: impl Words) -> egui::Button<'static> {
        egui::Button::new(text.words())
    }
}

pub struct Label;

#[allow(clippy::new_ret_no_self)]
impl Label {
    pub fn new(text: impl Words) -> egui::Label {
        egui::Label::new(text.words())
    }
}
