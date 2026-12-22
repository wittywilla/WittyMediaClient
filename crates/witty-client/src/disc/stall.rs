//! What to do about a picture that stands still. Looked at once a second; it knows no clock and no player.

/// Standing still this many seconds within [`NEAR_END`] of the end is the end: some streams stop a moment short of it.
pub const ENDED_AFTER: u32 = 3;
/// A hole in what is buffered is stepped over once it has held the picture up this many seconds.
pub const NUDGE_AFTER: u32 = 8;
const NEAR_END: f64 = 2.5;
/// A stretch that starts further on than this isn't the other side of a hole: it's somewhere else.
const HOLE: f64 = 1.5;
/// How far past the hole's edge to land.
const PAST: f64 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Wait,
    /// It is over.
    Ended,
    /// Go on from here, on the other side of a hole.
    Nudge(f64),
}

/// The start of the next buffered stretch, when it is just ahead.
fn gap_ahead(buffered: &[(f64, f64)], at: f64) -> Option<f64> {
    buffered.iter().map(|(start, _)| *start).find(|start| *start > at + 0.01 && *start - at < HOLE)
}

/// `still` is how many seconds in a row the picture hasn't moved. `end` is 0 when it isn't known.
pub fn step(still: u32, at: f64, end: f64, seeking: bool, buffered: &[(f64, f64)]) -> Step {
    if still >= ENDED_AFTER && end > 0.0 && end - at < NEAR_END {
        return Step::Ended;
    }
    // A seek that is still loading takes as long as it takes.
    if seeking || still < NUDGE_AFTER {
        return Step::Wait;
    }
    gap_ahead(buffered, at).map_or(Step::Wait, |to| Step::Nudge(to + PAST))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seek_still_loading_is_waited_for_however_long_it_takes() {
        assert_eq!(step(NUDGE_AFTER + 20, 2327.0, 5171.0, true, &[(0.0, 40.0)]), Step::Wait);
    }

    #[test]
    fn waiting_for_the_next_piece_with_nothing_buffered_ahead_is_no_hole() {
        assert_eq!(step(NUDGE_AFTER + 5, 2327.0, 5171.0, false, &[(2320.0, 2327.02)]), Step::Wait);
        assert_eq!(step(NUDGE_AFTER + 5, 2327.0, 5171.0, false, &[]), Step::Wait);
    }

    #[test]
    fn a_hole_is_stepped_over_once_it_has_held_the_picture_long_enough() {
        let buffered = [(100.0, 120.3), (120.9, 160.0)];
        assert_eq!(step(NUDGE_AFTER - 1, 120.3, 5171.0, false, &buffered), Step::Wait);
        assert_eq!(step(NUDGE_AFTER, 120.3, 5171.0, false, &buffered), Step::Nudge(120.9 + PAST));
    }

    #[test]
    fn a_far_off_stretch_is_not_a_hole_to_jump_into() {
        assert_eq!(step(NUDGE_AFTER, 120.0, 5171.0, false, &[(100.0, 120.0), (400.0, 420.0)]), Step::Wait);
    }

    #[test]
    fn standing_still_near_the_end_counts_as_ended_seeking_or_not() {
        for seeking in [false, true] {
            assert_eq!(step(ENDED_AFTER, 58.5, 60.0, seeking, &[(0.0, 58.5)]), Step::Ended);
            assert_eq!(step(ENDED_AFTER - 1, 58.5, 60.0, seeking, &[(0.0, 58.5)]), Step::Wait);
        }
        assert_eq!(step(ENDED_AFTER, 58.5, 0.0, false, &[]), Step::Wait, "an end nobody knows");
    }
}
