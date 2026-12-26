use scene_logic::atlas::{AtlasError, Frame, Rotation, Trim, select_texture};
use scene_logic::uv::{PixelRect, TextureSize, UvRect};

#[test]
fn particle_texture_reads_only_the_declared_field_from_particle_plists() {
    use scene_logic::asset::{AssetPath, PathUse};
    use scene_logic::atlas::{
        ParticleSourceError, ParticleTexture, ParticleTextureError, particle_texture,
        particle_texture_source,
    };
    use scene_logic::plist::Value;
    use std::{collections::BTreeMap, rc::Rc};

    let particle = BTreeMap::from([
        ("emitterType".to_owned(), Rc::new(Value::Integer(0))),
        ("maxParticles".to_owned(), Rc::new(Value::Integer(1))),
        ("particleLifespan".to_owned(), Rc::new(Value::Real(1.0))),
    ]);
    let mut fields = particle.clone();
    let usage = PathUse::Runtime;
    let source = AssetPath::new("./assets/effect/emitter.plist", usage).unwrap();
    fields.insert("imageData".to_owned(), Rc::new(Value::Data(vec![1, 2])));
    assert_eq!(
        particle_texture(&Value::Object(fields.clone())),
        Err(ParticleTextureError::MissingImage)
    );
    fields.insert(
        "textureFileName".into(),
        Rc::new(Value::String("./images/dot.png".into())),
    );
    let external = Value::Object(fields.clone());
    assert_eq!(
        particle_texture_source(&external, source, None, usage),
        Ok(ParticleTexture::External(
            "./assets/effect/images/dot.png".into()
        ))
    );
    assert_eq!(
        particle_texture_source(&external, source, Some("custom.png"), usage),
        Ok(ParticleTexture::External(
            "./assets/effect/custom.png".into()
        ))
    );
    assert_eq!(
        particle_texture_source(&external, source, Some("../other.png"), usage),
        Err(ParticleSourceError::InvalidReference)
    );
    fields.insert(
        "textureImageData".to_owned(),
        Rc::new(Value::String("AwQ=".to_owned())),
    );
    assert_eq!(
        particle_texture(&Value::Object(fields.clone()))
            .unwrap()
            .as_ref(),
        [3, 4]
    );
    assert!(matches!(
        particle_texture_source(&Value::Object(fields.clone()), source, Some("custom.png"), usage),
        Ok(ParticleTexture::Embedded(bytes)) if bytes.as_ref() == [3, 4]
    ));
    fields.insert("frames".to_owned(), Rc::new(Value::Object(BTreeMap::new())));
    assert_eq!(
        particle_texture(&Value::Object(fields)),
        Err(ParticleTextureError::InvalidParticle)
    );
    let mut invalid = particle;
    invalid.insert(
        "textureImageData".to_owned(),
        Rc::new(Value::Data(Vec::new())),
    );
    assert_eq!(
        particle_texture(&Value::Object(invalid)),
        Err(ParticleTextureError::InvalidImage)
    );
}

#[test]
fn packed_rotation_and_trim_restore_into_original_sprite_coordinates() {
    let atlas = TextureSize::new(32, 32).unwrap();
    let frame = Frame {
        packed: PixelRect::new([6, 9], [4, 6], atlas).unwrap(),
        rotation: Rotation::Clockwise,
        original: TextureSize::new(10, 10).unwrap(),
        trim: Trim::CenterOffset([1.0, 2.0]),
    };
    let full = frame.restore(atlas, UvRect::FULL).unwrap();
    assert_eq!(full.output, [10, 10]);
    assert_eq!(full.copy.unwrap().origin, [3, 1]);
    assert_eq!(
        full.copy.unwrap().upright_transform().0,
        [0.0, -1.0, 1.0, 0.0, 3.0, 5.0]
    );
    let crop = UvRect::new([0.4, 0.2, 0.7, 0.4]).unwrap();
    let plan = frame.restore(atlas, crop).unwrap();
    assert_eq!(plan.output, [3, 2]);
    let copy = plan.copy.unwrap();
    assert_eq!(copy.packed.origin(), [7, 10]);
    assert_eq!(copy.packed.size(), [2, 3]);
    assert_eq!(copy.origin, [0, 0]);
    assert_eq!(copy.upright_transform().0, [0.0, -1.0, 1.0, 0.0, 0.0, 2.0]);
    let opposite = Frame {
        rotation: Rotation::Counterclockwise,
        ..frame
    }
    .restore(atlas, crop)
    .unwrap();
    let opposite = opposite.copy.unwrap();
    assert_eq!(opposite.packed.origin(), [7, 11]);
    assert_eq!(
        opposite.upright_transform().0,
        [0.0, 1.0, -1.0, 0.0, 3.0, 0.0]
    );
    assert!(
        frame
            .restore(atlas, UvRect::new([0.0, 0.8, 1.0, 1.0]).unwrap())
            .unwrap()
            .copy
            .is_none()
    );
}

#[test]
fn invalid_frame_bounds_and_ambiguous_textures_are_distinct() {
    let atlas = TextureSize::new(16, 16).unwrap();
    let frame = Frame {
        packed: PixelRect::new([8, 4], [4, 4], atlas).unwrap(),
        rotation: Rotation::None,
        original: TextureSize::new(4, 4).unwrap(),
        trim: Trim::TopLeft([1, 0]),
    };
    assert_eq!(
        frame.restore(atlas, UvRect::FULL),
        Err(AtlasError::InvalidTrim)
    );
    assert_eq!(
        frame.restore(TextureSize::new(8, 8).unwrap(), UvRect::FULL),
        Err(AtlasError::InvalidPackedRect)
    );
    assert_eq!(select_texture([]), Err(AtlasError::TextureMissing));
    assert_eq!(select_texture(["a.png", "a.png"]), Ok("a.png"));
    assert_eq!(
        select_texture(["a.png", "b.png"]),
        Err(AtlasError::TextureAmbiguous)
    );
}

#[test]
fn plist_frame_variants_produce_the_same_rotated_sprite_plan() {
    use scene_logic::atlas::{
        FrameError, atlas_coordinate_values, plist_frame_geometry, plist_frames,
    };
    use scene_logic::plist::Value;
    use std::rc::Rc;

    let object = |entries: Vec<(&str, Value)>| {
        Value::Object(
            entries
                .into_iter()
                .map(|(name, value)| (name.to_owned(), Rc::new(value)))
                .collect(),
        )
    };
    let string = |text: &str| Value::String(text.to_owned());
    assert_eq!(
        atlas_coordinate_values(&string("{{10, 20}, {4, 8}}")),
        Some([10.0, 20.0, 4.0, 8.0])
    );
    for invalid in ["{{1 0,20},{4,8}}", "{{1}0,20},{4,8}}", "{{10,,20},{4,8}}"] {
        assert_eq!(atlas_coordinate_values::<4>(&string(invalid)), None);
    }
    let plist = |rect_key: &str, rect: &str, trim: &str| {
        object(vec![(
            "frames",
            object(vec![(
                "hero",
                object(vec![
                    (rect_key, string(rect)),
                    ("rotated", Value::Boolean(true)),
                    ("sourceSize", string("{10,12}")),
                    ("spriteSize", string(trim)),
                    ("offset", string("{1,-2}")),
                ]),
            )]),
        )])
    };
    let atlas = TextureSize::new(64, 64).unwrap();
    let packed =
        plist_frames(&plist("frameRect", "{{10,20},{8,4}}", "{4,8}"), atlas).unwrap()["hero"];
    let logical =
        plist_frames(&plist("textureRect", "{{10,20},{4,8}}", "{4,8}"), atlas).unwrap()["hero"];
    assert_eq!(packed, logical);
    let plan = packed.restore(atlas, UvRect::FULL).unwrap();
    assert_eq!(plan.output, [10, 12]);
    assert_eq!(plan.copy.unwrap().origin, [4, 4]);
    let declared_trim = plist("textureRect", "{{10,20},{5,8}}", "{4,8}");
    assert_eq!(
        plist_frames(&declared_trim, atlas).unwrap()["hero"],
        logical
    );
    let geometry = plist_frame_geometry(&declared_trim).unwrap()["hero"];
    assert_eq!(geometry.packed_origin(), [10, 20]);
    assert_eq!(geometry.packed_size(), [8, 4]);
    assert_eq!(geometry.packed_extent(), [18, 24]);
    assert_eq!(geometry.original(), TextureSize::new(10, 12).unwrap());
    assert_eq!(geometry.rotation(), Rotation::Clockwise);
    assert_eq!(geometry.trim_origin(), [4, 4]);
    assert_eq!(geometry.bind(atlas).unwrap(), logical);
    let too_small = TextureSize::new(17, 24).unwrap();
    assert_eq!(geometry.bind(too_small), Err(AtlasError::InvalidPackedRect));
    assert_eq!(
        plist_frames(&declared_trim, too_small),
        Err(FrameError::InvalidFrame("hero".to_owned()))
    );
    assert_eq!(
        plist_frame_geometry(&plist("textureRect", "{{10,20},{0,8}}", "{4,8}")),
        Err(FrameError::InvalidFrame("hero".to_owned()))
    );
}

mod textures {
    use super::AtlasError;
    use scene_logic::asset::{AssetPath, PathUse, TextureStorage};
    use scene_logic::atlas::{AtlasTexture, TextureError, atlas_page_names, plist_texture};
    use scene_logic::plist::{Value, xml_tree};

    fn document(field: &str, tag: &str, value: &str) -> std::rc::Rc<Value> {
        xml_tree(&serde_json::json!({"tag":"dict","children":[
            {"tag":"key","text":"metadata","children":[]},
            {"tag":"dict","children":[
                {"tag":"key","text":field,"children":[]},
                {"tag":tag,"text":value,"children":[]}
            ]}
        ]}))
        .unwrap()
    }

    #[test]
    fn embedded_data_takes_precedence_unless_external_storage_is_required() {
        let path = AssetPath::new("./assets/ui/panel.plist", PathUse::Runtime).unwrap();
        let embedded = document("textureImageData", "data", "AQI=");
        let AtlasTexture::Embedded(bytes) =
            plist_texture(&embedded, path, None, Some("explicit.png"), None).unwrap()
        else {
            panic!("expected embedded data");
        };
        assert_eq!(&*bytes, &[1, 2]);
        assert_eq!(
            plist_texture(&embedded, path, Some(TextureStorage::External), None, None),
            Err(TextureError::StorageMismatch)
        );
    }

    #[test]
    fn external_lookup_checks_metadata_and_fallback_paths() {
        let path = AssetPath::new("./assets/ui/panel.plist", PathUse::Runtime).unwrap();
        let metadata = document("realTextureFileName", "string", "textures/page.jpg");
        let AtlasTexture::External(candidates) =
            plist_texture(&metadata, path, None, Some("explicit.png"), None).unwrap()
        else {
            panic!("expected texture candidates");
        };
        assert_eq!(
            candidates.select(|candidate| match candidate {
                "./assets/ui/textures/page.jpg" => Some("registered/page.jpg"),
                "./assets/ui/panel.png" => Some("registered/panel.png"),
                _ => None,
            }),
            Ok("registered/page.jpg")
        );
        assert_eq!(
            plist_texture(&metadata, path, None, Some("../escape.png"), None),
            Err(TextureError::InvalidReference)
        );
        for name in ["", "panel.pvr.ccz", "../outside.png", "C:/export/panel.png"] {
            let metadata = document("realTextureFileName", "string", name);
            let AtlasTexture::External(candidates) =
                plist_texture(&metadata, path, None, None, None).unwrap()
            else {
                panic!("expected texture candidates");
            };
            assert_eq!(
                candidates.select(|candidate| (candidate == "./assets/ui/panel.png")
                    .then_some(candidate.to_owned())),
                Ok("./assets/ui/panel.png".into())
            );
            assert_eq!(
                candidates.runtime_tiers(),
                [vec!["./assets/ui/panel.png", "./assets/ui/panel.jpg"]]
            );
        }
        let metadata = document("realTextureFileName", "string", "./textures/page.jpg");
        let AtlasTexture::External(relative_candidates) =
            plist_texture(&metadata, path, None, None, None).unwrap()
        else {
            panic!("expected texture candidates");
        };
        assert_eq!(
            relative_candidates.tiers()[0],
            ["./assets/ui/textures/page.jpg"]
        );
    }

    #[test]
    fn atlas_pages_are_the_last_lookup_tier_and_must_be_unambiguous() {
        let path = AssetPath::new("./assets/ui/panel.plist", PathUse::Runtime).unwrap();
        let metadata = document("realTextureFileName", "string", "textures/page.jpg");
        let AtlasTexture::External(candidates) =
            plist_texture(&metadata, path, None, Some("explicit.png"), None).unwrap()
        else {
            panic!("expected texture candidates");
        };
        let frames = xml_tree(&serde_json::json!({"tag":"dict","children":[
            {"tag":"key","text":"page.png","children":[]},
            {"tag":"dict","children":[
                {"tag":"key","text":"x","children":[]},
                {"tag":"dict","children":[
                    {"tag":"key","text":"frame","children":[]},
                    {"tag":"string","text":"{0,0,1,1}","children":[]}
                ]}
            ]},
            {"tag":"key","text":"other.JPG","children":[]},
            {"tag":"dict","children":[]},
            {"tag":"key","text":"sprite.png","children":[]},
            {"tag":"dict","children":[
                {"tag":"key","text":"frame","children":[]},
                {"tag":"string","text":"{0,0,1,1}","children":[]}
            ]}
        ]}))
        .unwrap();
        let parsed = scene_logic::atlas::frame_geometry(&frames).unwrap();
        assert!(parsed.contains_key("page.png/x"));
        let candidates = candidates
            .with_page_names(path, atlas_page_names(&frames))
            .unwrap();
        assert_eq!(
            candidates.tiers().last().unwrap(),
            &["./assets/ui/other.JPG", "./assets/ui/page.png"]
        );
        let candidates = candidates.with_page_names(path, ["preview.webp"]).unwrap();
        assert_eq!(
            candidates.runtime_tiers(),
            [
                vec!["./assets/ui/explicit.png"],
                vec!["./assets/ui/textures/page.jpg"],
                vec!["./assets/ui/panel.png", "./assets/ui/panel.jpg"],
                vec!["./assets/ui/other.JPG", "./assets/ui/page.png"],
            ]
        );
        assert_eq!(
            candidates.select(|candidate| match candidate {
                "./assets/ui/other.JPG" => Some("registered/other.jpg"),
                "./assets/ui/page.png" => Some("registered/page.png"),
                _ => None,
            }),
            Err(TextureError::Lookup(AtlasError::TextureAmbiguous))
        );
        assert_eq!(
            candidates.with_page_names(path, ["../escape.png"]),
            Err(TextureError::InvalidReference)
        );
    }
}
