//! What the game says about a chart that is not in the list. The texts of the format itself are English like its tags.

use rsing_library::SkipReason;

use crate::i18n::{message, tr};

fn detail(texts: &[String]) -> String {
    texts.join(", ")
}

/// Why a chart is not in the song list.
pub fn skip_reason(reason: &SkipReason) -> String {
    match reason {
        SkipReason::Invalid(problems) => {
            message("Not valid: {problem}", &[("problem", detail(problems))])
        }
        SkipReason::AudioMissing(name) => {
            message("Audio file missing: {name}", &[("name", name.clone())])
        }
        SkipReason::Unreadable => tr("The file cannot be read.").into(),
        SkipReason::OtherChart(name) => {
            message("{name} stands for this folder", &[("name", name.clone())])
        }
        SkipReason::FolderMissing => tr("The folder does not exist.").into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_reason_names_what_it_is_about() {
        let name = || "a.mp3".to_string();
        for (reason, told) in [
            (SkipReason::Invalid(vec!["x".into(), "y".into()]), "x, y"),
            (SkipReason::AudioMissing(name()), "a.mp3"),
            (SkipReason::OtherChart(name()), "a.mp3"),
        ] {
            assert!(skip_reason(&reason).contains(told), "{reason:?}");
        }
        assert_ne!(
            skip_reason(&SkipReason::Unreadable),
            skip_reason(&SkipReason::FolderMissing)
        );
    }
}
