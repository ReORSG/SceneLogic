use scene_logic::asset::{
    AssetPath, ImageSource, PathError, PathUse, TextureStorage, dictionary_path_key,
};

#[test]
fn asset_identity_preserves_directories_and_folds_only_the_filename() {
    let path = AssetPath::new("./assets/Pictures/menu A.PNG", PathUse::Runtime).unwrap();
    assert_eq!(path.relative(), "Pictures/menu A.PNG");
    assert_eq!(path.key(), "Pictures/menu a.png");
    assert_eq!(dictionary_path_key(path.relative()), path.key());
    assert_eq!(dictionary_path_key("Scenes/Écran.PNG"), "Scenes/Écran.png");
    assert!(path.runtime_dictionary());
    assert_ne!(
        path.key(),
        AssetPath::new("./assets/pictures/menu a.png", PathUse::Runtime)
            .unwrap()
            .key()
    );
    for invalid in [
        "./assets//item.png",
        "./assets/a/../b.png",
        "./assets/%2e/item.png",
        "./assets/a#b.png",
    ] {
        assert_eq!(
            AssetPath::new(invalid, PathUse::Runtime),
            Err(PathError::InvalidSegment)
        );
    }
    assert_eq!(
        AssetPath::new("./assets/folder/.scene_generated/a.png", PathUse::Authoring),
        Err(PathError::Generated)
    );
    assert_eq!(
        AssetPath::new("./assets/DICT/Generations/1", PathUse::Authoring),
        Err(PathError::Reserved)
    );
    assert_eq!(
        AssetPath::new("./assets/data/a.png", PathUse::Runtime),
        Err(PathError::Reserved)
    );
}

#[test]
fn authoring_formats_and_original_plist_dependencies_are_distinct() {
    let webp = AssetPath::new("./assets/images/a.webp", PathUse::Authoring).unwrap();
    assert!(ImageSource::file(webp, None, PathUse::Authoring).is_ok());
    assert_eq!(
        ImageSource::file(webp, None, PathUse::Runtime),
        Err(PathError::Format)
    );
    assert!(!webp.runtime_dictionary());
    let atlas = AssetPath::new("./assets/images/a.PLIST", PathUse::Runtime).unwrap();
    let sprite = ImageSource::plist(atlas, "icon.png", Some(TextureStorage::Embedded)).unwrap();
    assert_eq!(sprite.dependency(), atlas);
    assert_eq!(
        ImageSource::plist(atlas, "", None),
        Err(PathError::SpriteName)
    );
}
