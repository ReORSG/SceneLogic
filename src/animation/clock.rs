use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HiddenPlayback {
    Continue,
    Pause,
    Restart,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockError {
    InvalidTimestamp,
    Reversed,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlaybackTime {
    pub first: bool,
    pub seconds: f64,
}

#[derive(Clone)]
struct Playback {
    shown: bool,
    playing: bool,
    pending_first: bool,
    held_ms: f64,
    start_ms: Option<f64>,
}

impl Playback {
    fn elapsed(&self, now_ms: f64) -> f64 {
        // Total running time = saved duration + time since the current start.
        self.held_ms + self.start_ms.map_or(0.0, |start| now_ms - start)
    }

    fn pause(&mut self, now_ms: f64) {
        self.held_ms = self.elapsed(now_ms);
        self.start_ms = None;
    }
}

#[derive(Clone)]
pub struct AnimationClock {
    policy: HiddenPlayback,
    last_ms: Option<f64>,
    foreground: bool,
    now_ms: f64,
    assets: BTreeMap<String, Playback>,
}

impl AnimationClock {
    pub fn new(policy: HiddenPlayback) -> Self {
        Self {
            policy,
            last_ms: None,
            foreground: true,
            now_ms: 0.0,
            assets: BTreeMap::new(),
        }
    }

    pub fn set_foreground(
        &mut self,
        foreground: bool,
        timestamp_ms: f64,
    ) -> Result<(), ClockError> {
        self.advance(timestamp_ms)?;
        self.foreground = foreground;
        Ok(())
    }

    pub fn set_visible(
        &mut self,
        name: &str,
        shown: bool,
        timestamp_ms: f64,
    ) -> Result<(), ClockError> {
        self.advance(timestamp_ms)?;
        if shown {
            let track = self.assets.entry(name.to_owned()).or_insert(Playback {
                shown: false,
                playing: true,
                pending_first: true,
                held_ms: 0.0,
                start_ms: None,
            });
            track.shown = true;
            if track.playing && track.start_ms.is_none() {
                track.start_ms = Some(self.now_ms);
            }
        } else if let Some(track) = self.assets.get_mut(name) {
            track.shown = false;
            match self.policy {
                HiddenPlayback::Continue => {}
                HiddenPlayback::Pause => track.pause(self.now_ms),
                HiddenPlayback::Restart => {
                    track.held_ms = 0.0;
                    track.start_ms = None;
                    track.pending_first = true;
                }
            }
        }
        Ok(())
    }

    pub fn set_playing(
        &mut self,
        name: &str,
        playing: bool,
        timestamp_ms: f64,
    ) -> Result<(), ClockError> {
        self.advance(timestamp_ms)?;
        if let Some(track) = self
            .assets
            .get_mut(name)
            .filter(|track| track.playing != playing)
        {
            track.playing = playing;
            if !playing {
                track.pause(self.now_ms);
            } else if track.shown || self.policy == HiddenPlayback::Continue {
                track.start_ms = Some(self.now_ms);
            }
        }
        Ok(())
    }

    pub fn sample(
        &mut self,
        name: &str,
        timestamp_ms: f64,
    ) -> Result<Option<PlaybackTime>, ClockError> {
        self.advance(timestamp_ms)?;
        Ok(self
            .assets
            .get_mut(name)
            .filter(|track| track.shown)
            .map(|track| {
                PlaybackTime {
                    first: std::mem::take(&mut track.pending_first),
                    // The input clock measures milliseconds and pose sampling uses seconds.
                    seconds: track.elapsed(self.now_ms) / 1000.0,
                }
            }))
    }

    pub fn reset(&mut self) {
        self.assets.clear();
        self.last_ms = None;
        self.now_ms = 0.0;
    }

    fn advance(&mut self, timestamp_ms: f64) -> Result<(), ClockError> {
        if !timestamp_ms.is_finite() || timestamp_ms < 0.0 {
            return Err(ClockError::InvalidTimestamp);
        }
        if let Some(last) = self.last_ms {
            if timestamp_ms < last {
                return Err(ClockError::Reversed);
            }
            if self.foreground {
                // Presentation time advances only by the foreground timestamp delta.
                self.now_ms += timestamp_ms - last;
            }
        }
        self.last_ms = Some(timestamp_ms);
        Ok(())
    }
}
