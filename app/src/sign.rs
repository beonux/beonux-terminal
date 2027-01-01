// SPDX-License-Identifier: MIT OR Apache-2.0
//! The sign beside a session: what its programs say that they do. Nobody guesses it from the text on
//! the screen, so a program that says nothing has no sign.

use beonux_terminal::terminal::{Progress, Status};
use gtk::prelude::*;

/// What a session does. A later one counts more, if its programs differ.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sign {
    /// Nothing is known, or there is nothing to do.
    #[default]
    Rests,
    /// A program waits after so many hundredths.
    Waits(u8),
    /// A program works. It may say how many hundredths are done.
    Works(Option<u8>),
    /// A program has told something that nobody has seen.
    News,
    /// A program has done its work, and nobody has seen it.
    Done,
    /// A program has stopped with a fault.
    Failed,
    /// A program cannot go on without a person.
    Needs,
}

impl Sign {
    /// The sign for a program that says this. `is_new` is whether nobody has seen its news.
    #[must_use]
    pub fn of(status: Option<Status>, progress: Option<Progress>, is_new: bool) -> Self {
        let news = if is_new { Self::News } else { Self::Rests };
        let said = status.map_or(Self::Rests, |status| Self::said(status, is_new));
        said.max(progress.map_or(Self::Rests, Self::shown))
            .max(news)
    }

    const fn said(status: Status, is_new: bool) -> Self {
        match status {
            Status::Blocked => Self::Needs,
            Status::Failed => Self::Failed,
            Status::Done if is_new => Self::Done,
            Status::Working => Self::Works(None),
            Status::Done | Status::Idle => Self::Rests,
        }
    }

    const fn shown(progress: Progress) -> Self {
        match progress {
            Progress::Failed(_) => Self::Failed,
            Progress::Working(part) => Self::Works(Some(part)),
            Progress::Unknown => Self::Works(None),
            Progress::Waiting(part) => Self::Waits(part),
        }
    }

    /// The rules of the style sheet for it. A part is shown in quarters.
    const fn classes(self) -> &'static [&'static str] {
        match self {
            Self::Rests => &["sign"],
            Self::Waits(_) => &["sign", "waits"],
            Self::Works(Some(0..=37)) => &["sign", "works", "quarter"],
            Self::Works(Some(38..=62)) => &["sign", "works", "half"],
            Self::Works(_) => &["sign", "works"],
            Self::News => &["sign", "news"],
            Self::Done => &["sign", "done"],
            Self::Failed => &["sign", "failed"],
            Self::Needs => &["sign", "needs"],
        }
    }

    /// The symbol in it, where a ring alone would not do.
    const fn symbol(self) -> Option<&'static str> {
        match self {
            Self::Done => Some("object-select-symbolic"),
            Self::Failed => Some("dialog-warning-symbolic"),
            _ => None,
        }
    }

    /// What it means, in English, for a person who cannot see it.
    #[must_use]
    pub fn meaning(self) -> String {
        match self {
            Self::Rests => String::new(),
            Self::Waits(part) => format!("Waiting, {part} %"),
            Self::Works(Some(part)) => format!("Working, {part} %"),
            Self::Works(None) => "Working".to_owned(),
            Self::News => "Has a notice".to_owned(),
            Self::Done => "Done".to_owned(),
            Self::Failed => "Failed".to_owned(),
            Self::Needs => "Needs you".to_owned(),
        }
    }

    /// Shows it here. It stands still, so it costs no work.
    pub fn show(self, place: &gtk::Image) {
        place.set_css_classes(self.classes());
        place.set_icon_name(self.symbol());
        place.set_visible(self != Self::Rests);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sign_says_what_the_program_said() {
        for (status, progress, is_new, sign) in [
            (None, None, false, Sign::Rests),
            (None, None, true, Sign::News),
            (Some(Status::Idle), None, false, Sign::Rests),
            (Some(Status::Working), None, false, Sign::Works(None)),
            (Some(Status::Done), None, true, Sign::Done),
            (Some(Status::Done), None, false, Sign::Rests),
            (Some(Status::Failed), None, false, Sign::Failed),
            (Some(Status::Blocked), None, false, Sign::Needs),
            (
                None,
                Some(Progress::Working(38)),
                false,
                Sign::Works(Some(38)),
            ),
            (None, Some(Progress::Unknown), false, Sign::Works(None)),
            (None, Some(Progress::Waiting(5)), false, Sign::Waits(5)),
            (None, Some(Progress::Failed(5)), true, Sign::Failed),
            (
                Some(Status::Blocked),
                Some(Progress::Unknown),
                true,
                Sign::Needs,
            ),
            (
                Some(Status::Working),
                Some(Progress::Working(7)),
                false,
                Sign::Works(Some(7)),
            ),
        ] {
            assert_eq!(
                Sign::of(status, progress, is_new),
                sign,
                "{status:?} {progress:?}"
            );
        }
    }

    #[test]
    fn every_sign_but_rest_has_a_look_and_a_meaning_of_its_own() {
        let signs = [
            Sign::Waits(1),
            Sign::Works(Some(0)),
            Sign::Works(Some(50)),
            Sign::Works(None),
            Sign::News,
            Sign::Done,
            Sign::Failed,
            Sign::Needs,
        ];
        for (at, sign) in signs.iter().enumerate() {
            for other in &signs[at + 1..] {
                assert_ne!(sign.classes(), other.classes());
                assert_ne!(sign.meaning(), other.meaning());
            }
        }
        assert_eq!(Sign::Rests.meaning(), "");
        assert_eq!(Sign::Failed.symbol(), Some("dialog-warning-symbolic"));
        assert_eq!(Sign::Done.symbol(), Some("object-select-symbolic"));
        assert_eq!(Sign::Needs.symbol(), None);
    }
}
