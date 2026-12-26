//! How the office looks. It changes only the materials, the furniture and the light of the drawing: never the floor
//! plan, who is where or what a click does. That is why [`office_life`](crate::office_life) does not know it.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum OfficeStyle {
    /// White, wood and color, with a lot of light.
    #[default]
    Startup,
    /// Glass, dark metal and carpet.
    Corporate,
    /// Dark walls and lines of light.
    GamerStudio,
}

impl OfficeStyle {
    pub const ALL: [Self; 3] = [Self::Startup, Self::Corporate, Self::GamerStudio];
}
