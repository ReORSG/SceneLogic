use crate::isometric::{DEFAULT_TILE, Isometric, IsometricError};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IsometricBindingError {
    Field(&'static str),
    Geometry(IsometricError),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IsometricBinding {
    pub projection: Isometric,
    pub position: [f64; 2],
}

impl IsometricBinding {
    pub fn parse(data: &Value) -> Result<Option<Self>, IsometricBindingError> {
        let Some(settings) = data.get("isometric") else {
            return Ok(None);
        };
        if settings.as_object().is_none_or(|fields| fields.len() != 6) {
            return Err(IsometricBindingError::Field("isometric"));
        }
        let projection = Isometric::new(
            [
                number(settings, "x")?,
                number(settings, "y")?,
                number(settings, "z")?,
            ],
            [
                number(settings, "tile_width")?,
                number(settings, "tile_height")?,
            ],
            settings["snap"]
                .as_bool()
                .ok_or(IsometricBindingError::Field("snap"))?,
        )
        .map_err(IsometricBindingError::Geometry)?;
        Ok(Some(Self {
            projection,
            position: [number(data, "px")?, number(data, "py")?],
        }))
    }

    pub fn initialize(position: [f64; 2]) -> Result<Self, IsometricBindingError> {
        let projection = Isometric::new([0.0; 3], DEFAULT_TILE, false)
            .map_err(IsometricBindingError::Geometry)?;
        Self {
            projection,
            position,
        }
        .move_to(position)
    }

    pub fn move_to(self, position: [f64; 2]) -> Result<Self, IsometricBindingError> {
        let (projection, position) = self
            .projection
            .update_from_world(position)
            .map_err(IsometricBindingError::Geometry)?;
        Ok(Self {
            projection,
            position,
        })
    }

    pub fn set_snap(self, snap: bool) -> Result<Self, IsometricBindingError> {
        let (projection, position) = self
            .projection
            .set_snap(snap, self.position)
            .map_err(IsometricBindingError::Geometry)?;
        Ok(Self {
            projection,
            position,
        })
    }

    pub fn write(self, data: &mut Value) -> Result<(), IsometricBindingError> {
        if !self.position.into_iter().all(f64::is_finite) {
            return Err(IsometricBindingError::Geometry(
                IsometricError::WorldPosition,
            ));
        }
        let fields = data
            .as_object_mut()
            .ok_or(IsometricBindingError::Field("image"))?;
        let [x, y, z] = self.projection.grid();
        let [width, height] = self.projection.tile();
        fields.insert("isometric".into(), json!({
            "x":x,"y":y,"z":z,"tile_width":width,"tile_height":height,"snap":self.projection.snap()
        }));
        fields.insert("px".into(), self.position[0].into());
        fields.insert("py".into(), self.position[1].into());
        Ok(())
    }
}

fn number(data: &Value, key: &'static str) -> Result<f64, IsometricBindingError> {
    data[key]
        .as_f64()
        .filter(|value| value.is_finite())
        .ok_or(IsometricBindingError::Field(key))
}
