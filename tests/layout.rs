use scene_logic::edit::AssetRef;
use scene_logic::layout::{Definition, LayoutError, LoadingFlags, SceneLayout, Show};

fn asset(name: &str) -> AssetRef {
    AssetRef::parse(name).unwrap()
}

#[test]
fn layout_combines_root_order_with_nested_absolute_layers() {
    let nested = [Show {
        definition: Definition {
            reference: asset("ui.image.inner"),
            data: &3,
            shows: Vec::new(),
        },
        layer: 0,
        loading: LoadingFlags::default(),
    }];
    let shows = [Show {
        definition: Definition {
            reference: asset("ui.toggle button.child"),
            data: &2,
            shows: nested.into(),
        },
        layer: 3,
        loading: LoadingFlags {
            critical: true,
            prefetch: false,
        },
    }];
    let roots = [
        Definition {
            reference: asset("ui.toggle button.parent"),
            data: &1,
            shows: shows.into(),
        },
        Definition {
            reference: asset("animation.title"),
            data: &4,
            shows: Vec::new(),
        },
        Definition {
            reference: asset("bgm.menu"),
            data: &5,
            shows: Vec::new(),
        },
        Definition {
            reference: asset("background.main"),
            data: &6,
            shows: Vec::new(),
        },
    ];
    let order = [asset("animation.title"), asset("ui.toggle button.parent")];
    let layout = SceneLayout::build(&roots, &order, &[asset("bgm.menu")], &[]).unwrap();
    assert!(
        layout
            .draw_order()
            .map(AssetRef::as_str)
            .eq(std::iter::once("background.main")
                .chain(layout.layers.iter().map(AssetRef::as_str)))
    );
    assert_eq!(
        layout
            .layers
            .iter()
            .map(AssetRef::as_str)
            .collect::<Vec<_>>(),
        [
            "ui.image.inner",
            "animation.title",
            "ui.toggle button.parent",
            "ui.toggle button.child"
        ]
    );
    assert_eq!(
        layout.nodes[&asset("ui.image.inner")]
            .owner
            .as_ref()
            .unwrap()
            .as_str(),
        "ui.toggle button.child"
    );
    assert!(
        layout.nodes[&asset("ui.toggle button.child")]
            .loading
            .critical
    );
    assert!(layout.nodes[&asset("bgm.menu")].loading.critical);
}

#[test]
fn invalid_order_layer_and_embedded_loading_fail_with_specific_errors() {
    let child = asset("ui.image.child");
    let parent = asset("ui.toggle button.parent");
    let shows = [Show {
        definition: Definition {
            reference: child.clone(),
            data: &0,
            shows: Vec::new(),
        },
        layer: 2,
        loading: LoadingFlags::default(),
    }];
    let roots = [Definition {
        reference: parent.clone(),
        data: &1,
        shows: shows.into(),
    }];
    assert!(matches!(
        SceneLayout::build(&roots, &[], &[], &[]),
        Err(LayoutError::MissingOrder(_))
    ));
    assert!(matches!(
        SceneLayout::build(&roots, &[child.clone(), parent.clone()], &[], &[]),
        Err(LayoutError::InvalidOrder(_))
    ));
    assert!(matches!(
        SceneLayout::build(
            &roots,
            std::slice::from_ref(&parent),
            std::slice::from_ref(&child),
            &[]
        ),
        Err(LayoutError::InvalidLoading(_))
    ));
    assert!(matches!(
        SceneLayout::build(&roots, &[parent], &[], &[]),
        Err(LayoutError::InvalidLayer(2))
    ));
}
