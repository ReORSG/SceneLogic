use scene_logic::edit::{AssetRef, Kind};
use scene_logic::index::{
    IndexDocumentError, IndexError, MAX_SCENE_ID, SceneId, SceneIndex, SceneIndexDocument,
};
use scene_logic::transition::SceneName;

fn sample_digest(name: &[u8]) -> [u8; 32] {
    let prefix = match name {
        b"home" => [0x4e, 0xa1, 0x40, 0x58, 0x81, 0x50],
        b"title" => [0xaa, 0xf2, 0x32, 0x06, 0x46, 0x10],
        b"menu/home" => [0x11, 0, 0, 0, 0, 1],
        b"other/home" => [0x11, 0, 0, 0, 0, 2],
        _ => panic!("unexpected hash input"),
    };
    let mut digest = [0; 32];
    digest[..6].copy_from_slice(&prefix);
    digest
}

#[test]
fn scene_index_matches_known_sha256_prefixes_and_round_trips() {
    let home = SceneName::new("home").unwrap();
    let title = SceneName::new("title").unwrap();
    let index = SceneIndex::build([title, home], sample_digest).unwrap();
    let entries = index
        .entries()
        .map(|(name, id)| (name, id.value()))
        .collect::<Vec<_>>();
    assert_eq!(entries, [(home, 0x4ea140588150), (title, 0xaaf232064610)]);
    assert_eq!(index.name(index.id(home).unwrap()), Some(home));
    let document = SceneIndexDocument::from_paths(
        ["./assets/scene/title.json", "./assets/scene/home.json"],
        sample_digest,
    )
    .unwrap();
    let json = serde_json::to_string(&document).unwrap();
    let parsed = SceneIndexDocument::parse(&json).unwrap();
    assert_eq!(parsed.verify(sample_digest).as_ref(), Ok(&index));
    assert_eq!(
        parsed.paths().collect::<Vec<_>>(),
        [
            ("home", "./assets/scene/home.json"),
            ("title", "./assets/scene/title.json")
        ]
    );
    let moved = SceneIndexDocument::from_paths(
        ["./assets/scene/title.json", "./assets/scene/menu/home.json"],
        sample_digest,
    )
    .unwrap();
    assert_ne!(moved.verify(sample_digest).as_ref(), Ok(&index));
    let nested = SceneIndexDocument::from_paths(
        [
            "./assets/scene/menu/home.json",
            "./assets/scene/other/home.json",
        ],
        sample_digest,
    )
    .unwrap();
    let nested_index = nested.verify(sample_digest).unwrap();
    assert_ne!(
        nested_index.id(SceneName::new("menu/home").unwrap()),
        nested_index.id(SceneName::new("other/home").unwrap())
    );
    for path in [
        "./assets/scene/../home.json",
        "./assets/scene/Menu/home.json",
        "./assets/scene//home.json",
        "./assets/scene/%2e/home.json",
        "./assets/scene/menu/scene_index.json",
    ] {
        assert_eq!(
            SceneIndexDocument::from_paths([path], sample_digest).unwrap_err(),
            IndexDocumentError::InvalidPath(path)
        );
    }
    let bad = SceneIndexDocument::parse(
        r#"{"scenes":[{"scene_id":1,"scene_name":"Title","path":"./assets/scene/title.json"}]}"#,
    )
    .unwrap();
    assert_eq!(
        bad.verify(sample_digest),
        Err(IndexDocumentError::InvalidName("Title"))
    );
    assert_eq!(SceneIndex::verify(entries, sample_digest), Ok(index));
    assert_eq!(
        SceneIndex::verify([(title, 1)], sample_digest),
        Err(IndexError::IdMismatch(title))
    );
    assert_eq!(
        SceneIndex::build([home, home], sample_digest),
        Err(IndexError::DuplicateName(home))
    );
    assert_eq!(
        SceneIndex::build([home, title], |_| sample_digest(b"home")),
        Err(IndexError::Collision {
            first: home,
            second: title
        })
    );
    assert_eq!(
        SceneIndex::build([home], |_| [0; 32]),
        Err(IndexError::InvalidId(home))
    );
    assert!(SceneId::new(MAX_SCENE_ID + 1).is_none());
}

#[test]
fn qualified_asset_refs_preserve_dots_in_names() {
    let reference = AssetRef::parse("ui.toggle button.chapter.1").unwrap();
    assert_eq!(reference.parts(), (Kind::Toggle, "chapter.1"));
    assert_eq!(
        AssetRef::parse("bgm.track.1").unwrap().parts(),
        (Kind::Bgm, "track.1")
    );
    assert!(AssetRef::parse("ui.button.").is_none());
    assert!(AssetRef::parse("ui.unknown.panel").is_none());
}
