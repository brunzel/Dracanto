//! Difficulty of a round in which every singer may have an own level.

use rsing_library::Settings;
use rsing_render::{Color, DrawList, Rect};
use rsing_scoring::Difficulty;

/// Stored levels of the first `players` positions.
pub fn of_players(settings: &Settings, players: usize) -> Vec<Difficulty> {
    (0..players)
        .map(|player| Difficulty::parse(settings.difficulty_of(player)).unwrap_or(Difficulty::Easy))
        .collect()
}

/// Give the first `players` positions one common level.
pub fn set_for_all(settings: &mut Settings, players: usize, level: Difficulty) {
    settings.difficulty = level.as_str().to_string();
    for own in settings.player_difficulties.iter_mut().take(players) {
        own.clear();
    }
}

/// The key D: move `player` to the next level, or everybody without one.
pub fn cycle(settings: &mut Settings, players: usize, player: Option<usize>) {
    let levels = of_players(settings, players);
    match player {
        Some(player) => {
            let own = levels[player].cycle().as_str();
            // The common level needs no entry, so it may still change later.
            let own = if own == settings.difficulty { "" } else { own };
            settings.set_difficulty_of(player, own);
        }
        None => set_for_all(settings, players, next_for_all(&levels)),
    }
}

/// Text key for the level of a whole round.
pub fn round_label(levels: &[Difficulty]) -> &'static str {
    match levels {
        [] => Difficulty::Easy.as_str(),
        [first, others @ ..] if others.iter().all(|level| level == first) => first.as_str(),
        _ => "mixed",
    }
}

/// The level that a change for everybody leads to. Singers with different
/// levels first meet at the easiest one, so nobody is suddenly judged more
/// strictly.
pub fn next_for_all(levels: &[Difficulty]) -> Difficulty {
    let easiest = levels
        .iter()
        .copied()
        .max_by(|a, b| a.pitch_tolerance().total_cmp(&b.pitch_tolerance()))
        .unwrap_or(Difficulty::Easy);
    if levels.iter().all(|level| *level == easiest) {
        easiest.cycle()
    } else {
        easiest
    }
}

/// Three rising bars, filled up to the level: readable without the word.
pub fn draw_level(list: &mut DrawList, area: Rect, level: Difficulty, on: Color, off: Color) {
    let filled = match level {
        Difficulty::Easy => 1,
        Difficulty::Medium => 2,
        Difficulty::Hard => 3,
    };
    let bar_w = area.w / 4.0;
    for bar in 0..3 {
        let bar_h = area.h * (0.45 + 0.275 * bar as f32);
        list.rrect(
            area.x + bar as f32 * bar_w * 1.5,
            area.bottom() - bar_h,
            bar_w,
            bar_h,
            bar_w / 2.5,
            if bar < filled { on } else { off },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Difficulty::{Easy, Hard, Medium};

    #[test]
    fn a_round_has_one_name_and_one_next_level() {
        assert_eq!(round_label(&[Hard]), "hard");
        assert_eq!(round_label(&[Medium; 4]), "medium");
        assert_eq!(round_label(&[Easy, Hard]), "mixed");
        assert_eq!(next_for_all(&[Easy]), Medium);
        assert_eq!(next_for_all(&[Hard, Hard]), Easy);
        assert_eq!(next_for_all(&[Hard, Medium]), Medium);
        assert_eq!(next_for_all(&[Medium, Easy, Hard]), Easy);
    }

    #[test]
    fn a_singer_changes_alone_and_everybody_together() {
        let mut settings = Settings {
            difficulty: "medium".into(),
            ..Default::default()
        };
        let levels = |settings: &Settings| of_players(settings, 3);
        assert_eq!(levels(&settings), [Medium; 3]);
        cycle(&mut settings, 3, Some(1));
        assert_eq!(levels(&settings), [Medium, Hard, Medium]);
        // The others still follow the common level.
        settings.difficulty = "easy".into();
        assert_eq!(levels(&settings), [Easy, Hard, Easy]);
        cycle(&mut settings, 3, Some(1));
        assert_eq!(settings.player_difficulties, ["", ""]);
        cycle(&mut settings, 3, Some(2));
        cycle(&mut settings, 3, None);
        assert_eq!(levels(&settings), [Easy; 3]);
        cycle(&mut settings, 3, None);
        assert_eq!(levels(&settings), [Medium; 3]);
        // A singer who is not on stage keeps the own level.
        settings.set_difficulty_of(3, "hard");
        cycle(&mut settings, 1, None);
        assert_eq!(of_players(&settings, 4), [Hard; 4]);
        settings.difficulty = "easy".into();
        assert_eq!(of_players(&settings, 4), [Easy, Easy, Easy, Hard]);
    }
}
