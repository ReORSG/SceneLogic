use scene_logic::audio::{
    Audio, AudioError, BgmCommand, BgmIntent, BgmSelection, BgmTarget, EffectCommand, EffectIntent,
    OwnedAudio, OwnedTrack, SceneMusic, Track, Volume, select_bgm,
};
use std::collections::BTreeSet;

#[test]
fn scene_music_distinguishes_active_playback_from_pending_requests() {
    assert!(!SceneMusic::Keep.stops_playing(&"old"));
    assert!(!SceneMusic::Keep.keeps_pending(Some(&"old")));
    assert!(SceneMusic::Silence.stops_playing(&"old"));
    assert!(!SceneMusic::Silence.keeps_pending(Some(&"old")));
    let next = SceneMusic::Track(&"next");
    assert!(next.stops_playing(&"old"));
    assert!(!next.stops_playing(&"next"));
    assert!(next.keeps_pending(Some(&"next")));
    assert!(!next.keeps_pending(Some(&"old")));
}

#[test]
fn bgm_selection_and_generation_refuse_stale_playback() {
    let registry = BTreeSet::from(["a", "b"]);
    assert_eq!(
        select_bgm(&registry, BgmSelection::Automatic),
        Ok(BgmTarget::Keep)
    );
    assert_eq!(
        select_bgm(&BTreeSet::from(["a"]), BgmSelection::Automatic),
        Ok(BgmTarget::Play("a"))
    );
    assert_eq!(
        select_bgm(&registry, BgmSelection::Named("unknown")),
        Err(AudioError::UnknownRegistration)
    );
    let mut audio = Audio::default();
    let track = Track {
        content_id: "hash-a",
        looped: true,
        volume: Volume::percent(75).unwrap(),
    };
    assert_eq!(track.volume.gain(), 0.75);
    let stale = audio.prepare_bgm(track).unwrap();
    audio.begin_scene().unwrap();
    assert_eq!(audio.finish_bgm(stale, true), Err(AudioError::Stale));
    let token = audio.prepare_bgm(track).unwrap();
    assert_eq!(
        audio.finish_bgm(token, false),
        Ok(BgmIntent::AwaitPermission)
    );
    assert_eq!(audio.finish_bgm(token, true), Ok(BgmIntent::Start(track)));
    let token = audio.prepare_bgm(track).unwrap();
    assert_eq!(audio.finish_bgm(token, true), Ok(BgmIntent::Keep));
    assert_eq!(audio.silence(), BgmIntent::Stop);
}

#[test]
fn owned_audio_keeps_track_and_effect_names_across_loading_boundaries() {
    let mut audio = OwnedAudio::default();
    let track = OwnedTrack {
        content_id: "theme".to_owned(),
        looped: true,
        volume: Volume::percent(100).unwrap(),
    };
    let music = audio.prepare_bgm(track.clone()).unwrap();
    assert_eq!(
        audio.finish_bgm(music, false),
        Ok(BgmCommand::AwaitPermission)
    );
    assert_eq!(
        audio.finish_bgm(music, true),
        Ok(BgmCommand::Start(track.clone()))
    );
    let generation = audio.generation();
    let EffectCommand::Load { token, reference } = audio
        .reserve_effect(generation, 10, format!("se.{}", "hit"))
        .unwrap()
    else {
        panic!("missing effect load");
    };
    drop(reference);
    assert_eq!(token.generation(), generation);
    assert!(token.sequence() > music.sequence());
    let replacement = OwnedTrack {
        content_id: "other".to_owned(),
        ..track.clone()
    };
    let outdated = audio.prepare_bgm(replacement.clone()).unwrap();
    let pending = audio.prepare_bgm(replacement).unwrap();
    assert!(!audio.cancel_bgm(outdated));
    assert_eq!(
        audio.finish_bgm(pending, false),
        Ok(BgmCommand::AwaitPermission)
    );
    assert!(audio.cancel_bgm(pending));
    assert_eq!(audio.finish_bgm(pending, true), Err(AudioError::Stale));
    assert_eq!(audio.generation(), generation);
    assert_eq!(
        audio.finish_effect(token, true),
        Ok(EffectCommand::Play {
            token,
            reference: "se.hit".to_owned()
        })
    );
    assert_eq!(audio.begin_scene().unwrap(), [token]);
    assert_eq!(audio.finish_effect(token, true), Err(AudioError::Stale));
    let next = audio.prepare_bgm(track).unwrap();
    assert_eq!(audio.finish_bgm(next, true), Ok(BgmCommand::Keep));
}

#[test]
fn effect_limit_includes_pending_loads_and_deduplicates_activations() {
    let mut audio = Audio::default();
    let generation = audio.generation();
    let EffectIntent::Load { token, .. } = audio.reserve_effect(generation, 0, "click").unwrap()
    else {
        panic!("missing load")
    };
    assert_eq!(
        audio.reserve_effect(generation, 0, "click"),
        Err(AudioError::DuplicateEffect)
    );
    for activation in 1..5 {
        audio
            .reserve_effect(generation, activation, "click")
            .unwrap();
    }
    assert_eq!(
        audio.reserve_effect(generation, 5, "click"),
        Err(AudioError::EffectLimit)
    );
    assert_eq!(
        audio.finish_effect(token, true),
        Ok(EffectIntent::Play {
            token,
            reference: "click"
        })
    );
    assert!(audio.release_effect(token));
    assert!(audio.reserve_effect(generation, 6, "click").is_ok());
    assert_eq!(audio.begin_scene().unwrap().len(), 5);
    assert_eq!(audio.finish_effect(token, true), Err(AudioError::Stale));
}
