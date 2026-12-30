//! Observations of the Hub and the rules that make the settings follow it.

use std::time::{Duration, Instant};

use crate::hub::HubRead;
use crate::preset::{LightingPreset, MusicPreset};
use crate::settings::{Mode, Settings};

/// How long a sink change keeps music mode when capture stops.
///
/// Capture that stops within this time after the last sink change does not make music mode
/// follow to Hub mode. The time counts from the sink change, not from when capture stopped.
pub const SINK_SETTLE: Duration = Duration::from_secs(15);

/// One look at the Hub and the playback output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observation {
    /// The music effect from helper `read`. -1 means the Hub shows no selection.
    pub music: i8,
    /// The lighting effect from helper `read`. -1 means the Hub shows no selection.
    pub lighting: i8,
    /// The value of `Capture::present`.
    pub capture: bool,
    /// The value of `Capture::client`.
    pub client: bool,
    /// The last non-empty default sink.
    pub sink: Option<String>,
    /// When the default sink last differed from the previous non-empty sink.
    pub sink_changed_at: Instant,
}

impl Observation {
    /// Builds the observation that follows `prev`.
    ///
    /// `sink_changed_at` becomes `now` when `sink` is non-empty and differs from the previous
    /// non-empty sink. Else it keeps the previous value. An empty or missing `sink` keeps the
    /// previous non-empty sink.
    pub fn new(
        prev: Option<&Self>,
        read: HubRead,
        capture: bool,
        client: bool,
        sink: Option<String>,
        now: Instant,
    ) -> Self {
        let sink = sink.filter(|sink| !sink.is_empty());
        let prev_sink = prev.and_then(|prev| prev.sink.as_ref());
        let (sink, sink_changed_at) = match (sink, prev) {
            (Some(sink), _) if Some(&sink) != prev_sink => (Some(sink), now),
            (Some(sink), Some(prev)) => (Some(sink), prev.sink_changed_at),
            (None, Some(prev)) => (prev.sink.clone(), prev.sink_changed_at),
            (_, None) => (None, now),
        };
        Self {
            music: read.music,
            lighting: read.lighting,
            capture,
            client,
            sink,
            sink_changed_at,
        }
    }
}

/// Returns the settings that follow a change that the user made in the Hub.
///
/// Returns None when `prev` is None or when no value changes.
pub fn follow(
    prev: Option<&Observation>,
    cur: &Observation,
    s: &Settings,
    now: Instant,
) -> Option<Settings> {
    let prev = prev?;
    let mut next = s.clone();

    if cur.capture && s.mode != Mode::Music {
        next.mode = Mode::Music;
    } else if !cur.capture
        && prev.capture
        && cur.client
        && s.mode == Mode::Music
        && now.saturating_duration_since(cur.sink_changed_at) > SINK_SETTLE
    {
        // The sink did not change and the Hub client stays, so the user turned off music
        // lighting in the Hub. A PipeWire restart removes the client too.
        next.mode = Mode::Hub;
    }

    if let Some(music) =
        changed(prev.music, cur.music, MusicPreset::to_wire(s.music)).and_then(MusicPreset::new)
    {
        next.music = Some(music);
        if cur.capture {
            next.mode = Mode::Music;
        }
    }

    if let Some(lighting) = changed(
        prev.lighting,
        cur.lighting,
        LightingPreset::to_wire(s.lighting),
    )
    .and_then(LightingPreset::new)
    {
        next.lighting = Some(lighting);
        if !cur.capture {
            next.mode = Mode::Lighting;
        }
    }

    (next != *s).then_some(next)
}

/// Returns the new index when both reads have a selection, the selection changed and it
/// differs from the saved value.
fn changed(prev: i8, cur: i8, saved: i8) -> Option<u8> {
    if cur >= 0 && prev >= 0 && cur != prev && cur != saved {
        u8::try_from(cur).ok()
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    fn base() -> Instant {
        Instant::now()
    }

    fn observation(music: i8, lighting: i8, capture: bool, changed_at: Instant) -> Observation {
        Observation {
            music,
            lighting,
            capture,
            client: true,
            sink: Some("speakers".to_owned()),
            sink_changed_at: changed_at,
        }
    }

    fn settings(mode: Mode, music: i8, lighting: i8) -> Settings {
        Settings {
            mode,
            music: u8::try_from(music).ok().and_then(MusicPreset::new),
            lighting: u8::try_from(lighting).ok().and_then(LightingPreset::new),
            ..Settings::default()
        }
    }

    /// Each row: prev (music, lighting, capture), cur (music, lighting, capture), seconds since
    /// the sink changed, saved (mode, music, lighting), and the expected result.
    #[rstest]
    // Rule 1: capture appears outside music mode.
    #[case::rule1_from_lighting((0, 1, false), (0, 1, true), 60, (Mode::Lighting, 0, 1), Some((Mode::Music, 0, 1)))]
    #[case::rule1_from_hub((0, 1, false), (0, 1, true), 60, (Mode::Hub, 0, 1), Some((Mode::Music, 0, 1)))]
    #[case::rule1_without_prev_capture((0, 1, true), (0, 1, true), 60, (Mode::Hub, 0, 1), Some((Mode::Music, 0, 1)))]
    #[case::rule1_no_match_already_music((0, 1, false), (0, 1, true), 60, (Mode::Music, 0, 1), None)]
    #[case::rule1_no_match_no_capture((0, 1, false), (0, 1, false), 60, (Mode::Lighting, 0, 1), None)]
    // Rule 2: capture stops in music mode and the sink did not change.
    #[case::rule2((0, 1, true), (0, 1, false), 16, (Mode::Music, 0, 1), Some((Mode::Hub, 0, 1)))]
    #[case::rule2_no_match_sink_changed((0, 1, true), (0, 1, false), 10, (Mode::Music, 0, 1), None)]
    #[case::rule2_no_match_at_15_s((0, 1, true), (0, 1, false), 15, (Mode::Music, 0, 1), None)]
    #[case::rule2_no_match_prev_no_capture((0, 1, false), (0, 1, false), 60, (Mode::Music, 0, 1), None)]
    #[case::rule2_no_match_not_music((0, 1, true), (0, 1, false), 60, (Mode::Lighting, 0, 1), None)]
    #[case::rule2_no_match_capture_on((0, 1, true), (0, 1, true), 60, (Mode::Music, 0, 1), None)]
    // Rule 3: the music selection changes in the Hub.
    #[case::rule3_with_capture((0, 1, true), (2, 1, true), 60, (Mode::Music, 0, 1), Some((Mode::Music, 2, 1)))]
    #[case::rule3_without_capture((0, 1, false), (2, 1, false), 60, (Mode::Hub, 0, 1), Some((Mode::Hub, 2, 1)))]
    #[case::rule3_from_none((0, 1, false), (2, 1, false), 60, (Mode::Hub, -1, 1), Some((Mode::Hub, 2, 1)))]
    #[case::rule3_no_match_cur_unset((0, 1, true), (-1, 1, true), 60, (Mode::Music, 0, 1), None)]
    #[case::rule3_no_match_prev_unset((-1, 1, true), (2, 1, true), 60, (Mode::Music, 0, 1), None)]
    #[case::rule3_no_match_unchanged((2, 1, true), (2, 1, true), 60, (Mode::Music, 0, 1), None)]
    #[case::rule3_no_match_already_saved((0, 1, true), (2, 1, true), 60, (Mode::Music, 2, 1), None)]
    // Rule 4: the lighting selection changes in the Hub.
    #[case::rule4_without_capture((0, 1, false), (0, 5, false), 60, (Mode::Hub, 0, 1), Some((Mode::Lighting, 0, 5)))]
    #[case::rule4_with_capture((0, 1, true), (0, 5, true), 60, (Mode::Music, 0, 1), Some((Mode::Music, 0, 5)))]
    #[case::rule4_from_none((0, 1, false), (0, 5, false), 60, (Mode::Lighting, 0, -1), Some((Mode::Lighting, 0, 5)))]
    #[case::rule4_no_match_cur_unset((0, 1, false), (0, -1, false), 60, (Mode::Hub, 0, 1), None)]
    #[case::rule4_no_match_prev_unset((0, -1, false), (0, 5, false), 60, (Mode::Hub, 0, 1), None)]
    #[case::rule4_no_match_unchanged((0, 5, false), (0, 5, false), 60, (Mode::Hub, 0, 1), None)]
    #[case::rule4_no_match_already_saved((0, 1, false), (0, 5, false), 60, (Mode::Hub, 0, 5), None)]
    // Rules in order: rule 4 runs after rule 2 and sets lighting mode.
    #[case::rule2_then_rule4((0, 1, true), (0, 5, false), 60, (Mode::Music, 0, 1), Some((Mode::Lighting, 0, 5)))]
    // Rule 3 with capture keeps music mode after rule 1.
    #[case::rule1_then_rule3((0, 1, false), (3, 1, true), 60, (Mode::Lighting, 0, 1), Some((Mode::Music, 3, 1)))]
    fn follow_rules(
        #[case] prev: (i8, i8, bool),
        #[case] cur: (i8, i8, bool),
        #[case] since_sink_change: u64,
        #[case] saved: (Mode, i8, i8),
        #[case] expected: Option<(Mode, i8, i8)>,
    ) {
        let start = base();
        let now = start + Duration::from_secs(100);
        let changed_at = now - Duration::from_secs(since_sink_change);
        let prev = observation(prev.0, prev.1, prev.2, changed_at);
        let cur = observation(cur.0, cur.1, cur.2, changed_at);
        let saved = settings(saved.0, saved.1, saved.2);
        let expected = expected.map(|(mode, music, lighting)| settings(mode, music, lighting));
        assert_eq!(follow(Some(&prev), &cur, &saved, now), expected);
    }

    /// Capture stops in music mode with a settled sink. Each row: whether the Hub client stays,
    /// and the expected mode.
    #[rstest]
    #[case::rule2_client_present_follows_to_hub(true, Some(Mode::Hub))]
    #[case::rule2_no_match_client_gone_after_pipewire_restart(false, None)]
    fn rule2_needs_the_client(#[case] client: bool, #[case] expected: Option<Mode>) {
        let now = base() + Duration::from_secs(100);
        let changed_at = now - Duration::from_secs(60);
        let prev = observation(0, 1, true, changed_at);
        let cur = Observation {
            client,
            ..observation(0, 1, false, changed_at)
        };
        let saved = settings(Mode::Music, 0, 1);
        let expected = expected.map(|mode| settings(mode, 0, 1));
        assert_eq!(follow(Some(&prev), &cur, &saved, now), expected);
    }

    #[test]
    fn first_observation_keeps_the_client() {
        let now = base();
        let first = Observation::new(None, read(0, 1), false, false, None, now);
        assert!(!first.client);
    }

    #[test]
    fn no_prev_gives_none() {
        let now = base();
        let cur = observation(2, 5, true, now);
        assert_eq!(follow(None, &cur, &settings(Mode::Hub, 0, 1), now), None);
    }

    #[test]
    fn gain_and_smoothness_stay_as_saved() {
        let now = base() + Duration::from_secs(100);
        let prev = observation(0, 1, false, now);
        let cur = observation(2, 1, true, now);
        let saved = Settings {
            gain: crate::Gain::new(7).unwrap(),
            smoothness: crate::Smoothness::new(3).unwrap(),
            ..settings(Mode::Lighting, 0, 1)
        };
        let next = follow(Some(&prev), &cur, &saved, now).unwrap();
        assert_eq!(next.gain, saved.gain);
        assert_eq!(next.smoothness, saved.smoothness);
    }

    fn read(music: i8, lighting: i8) -> HubRead {
        HubRead { music, lighting }
    }

    #[test]
    fn first_observation_marks_the_sink_change() {
        let now = base();
        let first = Observation::new(
            None,
            read(0, 1),
            true,
            true,
            Some("speakers".to_owned()),
            now,
        );
        assert_eq!(first.sink.as_deref(), Some("speakers"));
        assert_eq!(first.sink_changed_at, now);
        assert_eq!((first.music, first.lighting, first.capture), (0, 1, true));
    }

    #[test]
    fn same_sink_keeps_the_change_time() {
        let start = base();
        let first = Observation::new(
            None,
            read(0, 1),
            true,
            true,
            Some("speakers".to_owned()),
            start,
        );
        let later = start + Duration::from_secs(3);
        let next = Observation::new(
            Some(&first),
            read(0, 1),
            true,
            true,
            Some("speakers".to_owned()),
            later,
        );
        assert_eq!(next.sink_changed_at, start);
    }

    #[test]
    fn new_sink_updates_the_change_time() {
        let start = base();
        let first = Observation::new(
            None,
            read(0, 1),
            true,
            true,
            Some("speakers".to_owned()),
            start,
        );
        let later = start + Duration::from_secs(3);
        let next = Observation::new(
            Some(&first),
            read(0, 1),
            false,
            true,
            Some("headphones".to_owned()),
            later,
        );
        assert_eq!(next.sink.as_deref(), Some("headphones"));
        assert_eq!(next.sink_changed_at, later);
    }

    #[rstest]
    #[case(None)]
    #[case(Some(String::new()))]
    fn missing_sink_keeps_the_previous_sink(#[case] sink: Option<String>) {
        let start = base();
        let first = Observation::new(
            None,
            read(0, 1),
            true,
            true,
            Some("speakers".to_owned()),
            start,
        );
        let later = start + Duration::from_secs(3);
        let gap = Observation::new(Some(&first), read(0, 1), true, true, sink, later);
        assert_eq!(gap.sink.as_deref(), Some("speakers"));
        assert_eq!(gap.sink_changed_at, start);
        let back = Observation::new(
            Some(&gap),
            read(0, 1),
            true,
            true,
            Some("speakers".to_owned()),
            later,
        );
        assert_eq!(back.sink_changed_at, start);
    }

    #[test]
    fn first_observation_without_a_sink() {
        let now = base();
        let first = Observation::new(None, read(-1, -1), false, true, None, now);
        assert_eq!(first.sink, None);
        assert_eq!(first.sink_changed_at, now);
    }
}
