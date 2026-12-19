pub const DEFAULT_TILE: [f64; 2] = [128.0, 64.0];
const MAX_COORDINATE: f64 = 100_000.0;
const MAX_TILE: f64 = 4096.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IsometricError {
    Coordinate,
    TileSize,
    WorldPosition,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Isometric {
    grid: [f64; 3],
    tile: [f64; 2],
    snap: bool,
}

impl Isometric {
    pub fn new(grid: [f64; 3], tile: [f64; 2], snap: bool) -> Result<Self, IsometricError> {
        if !grid
            .iter()
            .all(|axis| (-MAX_COORDINATE..=MAX_COORDINATE).contains(axis))
        {
            return Err(IsometricError::Coordinate);
        }
        if !tile.iter().all(|axis| (1.0..=MAX_TILE).contains(axis)) {
            return Err(IsometricError::TileSize);
        }
        Ok(Self { grid, tile, snap })
    }

    pub fn grid(self) -> [f64; 3] {
        self.grid
    }

    pub fn tile(self) -> [f64; 2] {
        self.tile
    }

    pub fn snap(self) -> bool {
        self.snap
    }

    pub fn world(self) -> [f64; 2] {
        let [x, y, z] = self.grid;
        let [width, height] = self.tile;
        // World X = (x - y) * width/2; world Y = -(x + y) * height/2 + z * height.
        [(x - y) * width / 2.0, -(x + y) * height / 2.0 + z * height]
    }

    pub fn update_from_world(self, position: [f64; 2]) -> Result<(Self, [f64; 2]), IsometricError> {
        let [px, py] = position;
        if !position.into_iter().all(f64::is_finite) {
            return Err(IsometricError::WorldPosition);
        }
        let [width, height] = self.tile;
        let z = self.grid[2];
        // Undo the Z offset, then recover x and y from their sum and difference.
        let difference = 2.0 * px / width;
        let sum = -2.0 * (py - z * height) / height;
        let [mut x, mut y] = [(difference + sum) / 2.0, (sum - difference) / 2.0];
        if self.snap {
            x = round_editor(x);
            y = round_editor(y);
        }
        let updated = Self::new([x, y, z], self.tile, self.snap)?;
        let position = if self.snap { updated.world() } else { position };
        Ok((updated, position))
    }

    pub fn set_snap(
        self,
        snap: bool,
        saved_position: [f64; 2],
    ) -> Result<(Self, [f64; 2]), IsometricError> {
        if !saved_position.into_iter().all(f64::is_finite) {
            return Err(IsometricError::WorldPosition);
        }
        let mut updated = Self { snap, ..self };
        if !snap {
            return Ok((updated, saved_position));
        }
        updated.grid[0] = round_editor(updated.grid[0]);
        updated.grid[1] = round_editor(updated.grid[1]);
        Ok((updated, updated.world()))
    }

    pub fn residual(self, position: [f64; 2]) -> Result<[f64; 2], IsometricError> {
        if !position.into_iter().all(f64::is_finite) {
            return Err(IsometricError::WorldPosition);
        }
        let projected = self.world();
        // Residual = saved position - projected position; reading leaves both intact.
        Ok(std::array::from_fn(|axis| position[axis] - projected[axis]))
    }
}

fn round_editor(value: f64) -> f64 {
    // Math.round chooses the integer toward positive infinity at exact half ties.
    let lower = value.floor();
    let rounded = if value - lower >= 0.5 {
        lower + 1.0
    } else {
        lower
    };
    if rounded == 0.0 {
        rounded.copysign(value)
    } else {
        rounded
    }
}
