/// The chunk columns that get the lines of a biome tint: those near the camera, as a line further away is much thinner
/// than a pixel. Before the first camera position every column gets them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TintRange {
    // The chunk (x, z) the range lies around.
    center: Option<[i32; 2]>,
}

impl TintRange {
    /// How far the lines go from the centre, in chunks along each axis.
    pub const RADIUS: u32 = 6;
    /// How far the camera goes from the centre, in chunks along one axis, before the range follows it. A camera that goes
    /// to and fro over one chunk border moves nothing.
    pub const SLACK: u32 = 2;

    /// Whether the chunk column `column` gets lines.
    pub fn holds(&self, column: [i32; 2]) -> bool {
        self.center.is_none_or(|center| Self::apart(center, column) <= Self::RADIUS)
    }

    /// Puts the centre at the chunk `camera`.
    pub fn set(&mut self, camera: [i32; 2]) {
        self.center = Some(camera);
    }

    /// Follows the camera to the chunk `camera`. Gives the centre it leaves when that is `SLACK` chunks away, `None` when
    /// the range stays or had no centre.
    pub fn follow(&mut self, camera: [i32; 2]) -> Option<[i32; 2]> {
        let Some(center) = self.center else {
            self.set(camera);
            return None;
        };
        if Self::apart(center, camera) < Self::SLACK {
            return None;
        }
        self.set(camera);
        Some(center)
    }

    fn apart(a: [i32; 2], b: [i32; 2]) -> u32 {
        a[0].abs_diff(b[0]).max(a[1].abs_diff(b[1]))
    }
}
