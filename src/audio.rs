use std::collections::{BTreeMap, BTreeSet};

pub const MAX_SIMULTANEOUS_EFFECTS: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BgmSelection<'a> {
    Automatic,
    Named(&'a str),
    Silence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BgmTarget<'a> {
    Keep,
    Play(&'a str),
    Silence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioError {
    UnknownRegistration,
    Stale,
    Exhausted,
    DuplicateEffect,
    EffectLimit,
}

pub fn select_bgm<'a>(
    names: &BTreeSet<&'a str>,
    selection: BgmSelection<'_>,
) -> Result<BgmTarget<'a>, AudioError> {
    match selection {
        BgmSelection::Silence => Ok(BgmTarget::Silence),
        BgmSelection::Automatic => {
            let mut alternatives = names.iter().copied();
            Ok(match (alternatives.next(), alternatives.next()) {
                (Some(name), None) => BgmTarget::Play(name),
                _ => BgmTarget::Keep,
            })
        }
        BgmSelection::Named(name) => names
            .get(name)
            .copied()
            .map(BgmTarget::Play)
            .ok_or(AudioError::UnknownRegistration),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Volume(u8);

impl Volume {
    pub fn percent(value: u8) -> Option<Self> {
        (value <= 100).then_some(Self(value))
    }

    pub fn gain(self) -> f64 {
        // Linear gain is the configured percentage divided by 100.
        f64::from(self.0) / 100.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Track<'a> {
    pub content_id: &'a str,
    pub looped: bool,
    pub volume: Volume,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    generation: u64,
    sequence: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BgmIntent<'a> {
    Keep,
    Stop,
    Start(Track<'a>),
    AwaitPermission,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectIntent<'a> {
    Load { token: Token, reference: &'a str },
    Play { token: Token, reference: &'a str },
    Drop,
}

#[derive(Default)]
pub struct Audio<'a> {
    generation: u64,
    serial: u64,
    playing: Option<Track<'a>>,
    pending_bgm: Option<(Token, Track<'a>)>,
    seen_effects: BTreeSet<(u64, &'a str)>,
    effects: BTreeMap<u64, (&'a str, bool)>,
}

impl<'a> Audio<'a> {
    pub fn begin_scene(&mut self) -> Result<Vec<Token>, AudioError> {
        let current = self.generation;
        self.generation = current.checked_add(1).ok_or(AudioError::Exhausted)?;
        self.pending_bgm = None;
        self.seen_effects.clear();
        Ok(std::mem::take(&mut self.effects)
            .into_keys()
            .map(|sequence| Token {
                generation: current,
                sequence,
            })
            .collect())
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn prepare_bgm(&mut self, track: Track<'a>) -> Result<Token, AudioError> {
        let token = self.token()?;
        self.pending_bgm = Some((token, track));
        Ok(token)
    }

    pub fn finish_bgm(
        &mut self,
        token: Token,
        permitted: bool,
    ) -> Result<BgmIntent<'a>, AudioError> {
        let (_, track) = self
            .pending_bgm
            .filter(|(pending, _)| *pending == token && token.generation == self.generation)
            .ok_or(AudioError::Stale)?;
        if self.playing == Some(track) {
            self.pending_bgm = None;
            return Ok(BgmIntent::Keep);
        }
        if !permitted {
            return Ok(BgmIntent::AwaitPermission);
        }
        self.pending_bgm = None;
        self.playing = Some(track);
        Ok(BgmIntent::Start(track))
    }

    pub fn silence(&mut self) -> BgmIntent<'a> {
        self.pending_bgm = None;
        if self.playing.take().is_some() {
            BgmIntent::Stop
        } else {
            BgmIntent::Keep
        }
    }

    pub fn reserve_effect(
        &mut self,
        generation: u64,
        activation: u64,
        reference: &'a str,
    ) -> Result<EffectIntent<'a>, AudioError> {
        if generation != self.generation {
            return Err(AudioError::Stale);
        }
        if self.seen_effects.contains(&(activation, reference)) {
            return Err(AudioError::DuplicateEffect);
        }
        if self.effects.len() >= MAX_SIMULTANEOUS_EFFECTS {
            self.seen_effects.insert((activation, reference));
            return Err(AudioError::EffectLimit);
        }
        let token = self.token()?;
        self.seen_effects.insert((activation, reference));
        self.effects.insert(token.sequence, (reference, false));
        Ok(EffectIntent::Load { token, reference })
    }

    pub fn finish_effect(
        &mut self,
        token: Token,
        ready_and_permitted: bool,
    ) -> Result<EffectIntent<'a>, AudioError> {
        if token.generation != self.generation {
            return Err(AudioError::Stale);
        }
        let (reference, playing) = self
            .effects
            .get_mut(&token.sequence)
            .ok_or(AudioError::Stale)?;
        if *playing {
            return Err(AudioError::DuplicateEffect);
        }
        if ready_and_permitted {
            *playing = true;
            Ok(EffectIntent::Play { token, reference })
        } else {
            self.effects.remove(&token.sequence);
            Ok(EffectIntent::Drop)
        }
    }

    pub fn release_effect(&mut self, token: Token) -> bool {
        token.generation == self.generation && self.effects.remove(&token.sequence).is_some()
    }

    fn token(&mut self) -> Result<Token, AudioError> {
        self.serial = self.serial.checked_add(1).ok_or(AudioError::Exhausted)?;
        Ok(Token {
            generation: self.generation,
            sequence: self.serial,
        })
    }
}
