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

pub type Track<'a> = AudioTrack<&'a str>;
pub type OwnedTrack = AudioTrack<String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AudioTrack<Id> {
    pub content_id: Id,
    pub looped: bool,
    pub volume: Volume,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    generation: u64,
    sequence: u64,
}

impl Token {
    pub fn generation(self) -> u64 {
        self.generation
    }

    pub fn sequence(self) -> u64 {
        self.sequence
    }
}

pub type BgmIntent<'a> = BgmCommand<&'a str>;
pub type EffectIntent<'a> = EffectCommand<&'a str>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BgmCommand<Id> {
    Keep,
    Stop,
    Start(AudioTrack<Id>),
    AwaitPermission,
}

/// Scene activation may keep an active track while discarding a previous
/// request that never started. Those decisions are separate.
pub enum SceneMusic<'a, Id> {
    Keep,
    Silence,
    Track(&'a Id),
}

impl<Id: Eq> SceneMusic<'_, Id> {
    pub fn stops_playing(&self, content: &Id) -> bool {
        match self {
            Self::Keep => false,
            Self::Silence => true,
            Self::Track(next) => content != *next,
        }
    }

    pub fn keeps_pending(&self, content: Option<&Id>) -> bool {
        matches!(self, Self::Track(next) if content == Some(*next))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectCommand<Id> {
    Load { token: Token, reference: Id },
    Play { token: Token, reference: Id },
    Drop,
}

pub type Audio<'a> = AudioState<&'a str>;
pub type OwnedAudio = AudioState<String>;

pub struct AudioState<Id> {
    generation: u64,
    serial: u64,
    playing: Option<AudioTrack<Id>>,
    pending_bgm: Option<(Token, AudioTrack<Id>)>,
    seen_effects: BTreeMap<u64, BTreeSet<Id>>,
    effects: BTreeMap<u64, (Id, bool)>,
}

impl<Id> Default for AudioState<Id> {
    fn default() -> Self {
        Self {
            generation: 0,
            serial: 0,
            playing: None,
            pending_bgm: None,
            seen_effects: BTreeMap::new(),
            effects: BTreeMap::new(),
        }
    }
}

impl<Id: Clone + Ord> AudioState<Id> {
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

    pub fn prepare_bgm(&mut self, track: AudioTrack<Id>) -> Result<Token, AudioError> {
        let token = self.token()?;
        self.pending_bgm = Some((token, track));
        Ok(token)
    }

    /// Cancels only the matching pending request, preserving playback and effects.
    pub fn cancel_bgm(&mut self, token: Token) -> bool {
        if self
            .pending_bgm
            .as_ref()
            .is_some_and(|(pending, _)| *pending == token)
        {
            self.pending_bgm = None;
            true
        } else {
            false
        }
    }

    pub fn finish_bgm(
        &mut self,
        token: Token,
        permitted: bool,
    ) -> Result<BgmCommand<Id>, AudioError> {
        let (_, track) = self
            .pending_bgm
            .as_ref()
            .filter(|(pending, _)| *pending == token && token.generation == self.generation)
            .ok_or(AudioError::Stale)?;
        if self.playing.as_ref() == Some(track) {
            self.pending_bgm = None;
            return Ok(BgmCommand::Keep);
        }
        if !permitted {
            return Ok(BgmCommand::AwaitPermission);
        }
        let (_, track) = self.pending_bgm.take().ok_or(AudioError::Stale)?;
        self.playing = Some(track.clone());
        Ok(BgmCommand::Start(track))
    }

    pub fn silence(&mut self) -> BgmCommand<Id> {
        self.pending_bgm = None;
        if self.playing.take().is_some() {
            BgmCommand::Stop
        } else {
            BgmCommand::Keep
        }
    }

    pub fn reserve_effect(
        &mut self,
        generation: u64,
        activation: u64,
        reference: Id,
    ) -> Result<EffectCommand<Id>, AudioError> {
        if generation != self.generation {
            return Err(AudioError::Stale);
        }
        let seen = self.seen_effects.entry(activation).or_default();
        if seen.contains(&reference) {
            return Err(AudioError::DuplicateEffect);
        }
        if self.effects.len() >= MAX_SIMULTANEOUS_EFFECTS {
            seen.insert(reference);
            return Err(AudioError::EffectLimit);
        }
        let token = self.token()?;
        self.seen_effects
            .entry(activation)
            .or_default()
            .insert(reference.clone());
        self.effects
            .insert(token.sequence, (reference.clone(), false));
        Ok(EffectCommand::Load { token, reference })
    }

    /// Call after all SE requests for this activation have been submitted,
    /// including requests dropped at the simultaneous playback limit.
    /// Playback tokens remain valid independently of duplicate detection.
    pub fn finish_activation(
        &mut self,
        generation: u64,
        activation: u64,
    ) -> Result<(), AudioError> {
        if generation != self.generation {
            return Err(AudioError::Stale);
        }
        self.seen_effects.remove(&activation);
        Ok(())
    }

    pub fn finish_effect(
        &mut self,
        token: Token,
        ready_and_permitted: bool,
    ) -> Result<EffectCommand<Id>, AudioError> {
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
            Ok(EffectCommand::Play {
                token,
                reference: reference.clone(),
            })
        } else {
            self.effects.remove(&token.sequence);
            Ok(EffectCommand::Drop)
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
