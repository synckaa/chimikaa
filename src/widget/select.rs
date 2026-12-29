use std::fmt;

use iced::widget::pick_list;
use iced::{Element, Length};

use crate::domain::{Language, Quality, ThemePreference};
use crate::i18n;
use crate::theme::{self, Colors, FONT_REGULAR};

#[derive(Debug, Clone, PartialEq)]
struct QualityChoice {
    value: Quality,
    language: Language,
}

impl fmt::Display for QualityChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(i18n::quality_name(self.value))
    }
}

#[derive(Debug, Clone, PartialEq)]
struct ThemeChoice {
    value: ThemePreference,
    language: Language,
}

impl fmt::Display for ThemeChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(i18n::theme_label(self.value, self.language))
    }
}

pub fn quality_pick_list<'a, Message: 'a + Clone>(
    selected: Quality,
    language: Language,
    colors: Colors,
    width: Length,
    on_select: impl Fn(Quality) -> Message + 'a,
) -> Element<'a, Message> {
    let options: Vec<QualityChoice> = Quality::ALL
        .iter()
        .map(|value| QualityChoice {
            value: *value,
            language,
        })
        .collect();
    let selected = Some(QualityChoice {
        value: selected,
        language,
    });
    pick_list(options, selected, move |choice| on_select(choice.value))
        .width(width)
        .padding([10.0, 12.0])
        .text_size(theme::FONT_SIZE_BODY)
        .text_line_height(iced::Pixels(20.0))
        .font(FONT_REGULAR)
        .style(move |_theme, status| theme::pick_list_style(colors, status))
        .menu_style(move |_theme| theme::menu_style(colors))
        .into()
}

pub fn theme_pick_list<'a, Message: 'a + Clone>(
    selected: ThemePreference,
    language: Language,
    colors: Colors,
    width: Length,
    on_select: impl Fn(ThemePreference) -> Message + 'a,
) -> Element<'a, Message> {
    let options: Vec<ThemeChoice> = [
        ThemePreference::System,
        ThemePreference::Light,
        ThemePreference::Dark,
    ]
    .iter()
    .map(|value| ThemeChoice {
        value: *value,
        language,
    })
    .collect();
    let selected = Some(ThemeChoice {
        value: selected,
        language,
    });
    pick_list(options, selected, move |choice| on_select(choice.value))
        .width(width)
        .padding([10.0, 12.0])
        .text_size(theme::FONT_SIZE_BODY)
        .text_line_height(iced::Pixels(20.0))
        .font(FONT_REGULAR)
        .style(move |_theme, status| theme::pick_list_style(colors, status))
        .menu_style(move |_theme| theme::menu_style(colors))
        .into()
}

pub fn language_pick_list<'a, Message: 'a + Clone>(
    selected: Language,
    colors: Colors,
    width: Length,
    on_select: impl Fn(Language) -> Message + 'a,
) -> Element<'a, Message> {
    pick_list(Language::ALL, Some(selected), on_select)
        .width(width)
        .padding([10.0, 12.0])
        .text_size(theme::FONT_SIZE_BODY)
        .text_line_height(iced::Pixels(20.0))
        .font(FONT_REGULAR)
        .style(move |_theme, status| theme::pick_list_style(colors, status))
        .menu_style(move |_theme| theme::menu_style(colors))
        .into()
}
