use scene_logic::audio::{
    Audio, AudioError, BgmIntent, BgmSelection, BgmTarget, EffectIntent, Track, Volume, select_bgm,
};
use std::collections::BTreeSet;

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
