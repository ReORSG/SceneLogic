use crate::{json, migration::CURRENT_SCENE_VERSION, transition::SceneName};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

mod activation;
mod audio;
mod button;
mod draft_visibility;
mod edit;
mod frame;
mod isometric;
mod layout;
mod loading;
mod prepare;
mod scroll;
mod text;
mod transition;
mod visibility;
mod visual;
mod window;
pub use activation::{
    ActionOutcome, ActionTransition, ActionTransitionError, BoundActions, ButtonIntent,
    ControlIndexError, ControlIntent, IntentError, wire_control_index,
};
pub use audio::{
    AudioBindings, AudioRegistration, AudioSelection, AudioWireError, EffectBindingError,
    resolve_attached_effect,
};
pub use button::{
    ButtonAppearance, ButtonState, RepeatEdges, RepeatState, button_appearance,
    button_image_states, button_render_sources,
};
pub use draft_visibility::{DraftVisibility, draft_visibility};
pub use edit::{DocumentEditError, ImageState, ToggleGrouping, window_conversion_defaults};
pub use frame::{FrameAnimationPart, FrameAsset, FrameLabel, FrameState, SceneFrame};
pub use isometric::{IsometricBinding, IsometricBindingError};
pub use layout::{DocumentLayoutError, draft_root_order, draft_show_links, draft_visual_order};
pub use loading::{
    DocumentLoadError, LoadDiagnostics, asset_dependencies, embedded_particle_plists,
};
pub use prepare::{DocumentPrepareError, PreparedDocument};
pub use scroll::{
    ScrollGroupBinding, ScrollGroupError, button_opened_groups, scroll_commands,
    scroll_group_event_slots,
};
pub use text::{DocumentTextError, LabelError, attached_text};
pub use transition::{TransitionBinding, TransitionBindingError, button_transitions};
pub use visibility::DocumentVisibilityError;
pub(crate) use visual::uv_rect;
pub use visual::{VisualError, VisualSources, image_source, placement, visual_sources};
pub use window::{WindowBinding, WindowBindingError};

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SceneDocument {
    pub version: u32,
    pub scene: String,
    pub assets: Assets,
    pub asset_order: Vec<String>,
    pub critical: Vec<String>,
    pub prefetch: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub scroll_groups: BTreeMap<String, Value>,
}
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Assets {
    pub bgm: BTreeMap<String, Value>,
    pub se: BTreeMap<String, Value>,
    pub background: BTreeMap<String, Value>,
    pub ui: Ui,
    pub animation: BTreeMap<String, Value>,
}
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Ui {
    pub image: BTreeMap<String, Value>,
    pub button: BTreeMap<String, Value>,
    #[serde(rename = "toggle button")]
    pub toggle: BTreeMap<String, Value>,
    pub window: BTreeMap<String, Value>,
}

impl SceneDocument {
    /// Reads the wire envelope. Asset preparation is a separate validation step.
    pub fn parse(text: &str, expected_name: SceneName<'_>) -> Result<Self, String> {
        Self::from_value(json::parse_value(text)?, Some(expected_name.as_str()))
    }

    /// Validates an already decoded wire envelope, optionally against its
    /// expected catalogue name.
    pub fn from_value(value: Value, expected_name: Option<&str>) -> Result<Self, String> {
        let document: Self = serde_json::from_value(value).map_err(|error| error.to_string())?;
        if document.version != CURRENT_SCENE_VERSION
            || SceneName::new(&document.scene).is_none()
            || expected_name.is_some_and(|name| name != document.scene)
        {
            return Err("scene version or name mismatch".into());
        }
        Ok(document)
    }

    /// Serializes a parsed Scene for content identity. Object keys are sorted
    /// recursively; ordered fields such as layers and events retain their order.
    pub fn canonical_bytes(&self) -> Result<Vec<u8>, serde_json::Error> {
        json::canonical_bytes(serde_json::to_value(self)?)
    }
}
