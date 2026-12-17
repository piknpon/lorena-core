pub mod atomic;
pub mod error;
pub mod palette;
pub mod paths;
pub mod wm;

pub use atomic::{read_json_optional, write_atomic, write_json_atomic};
pub use error::{CoreError, CoreResult};
pub use palette::{ColorsState, Palette, SavedThemeEntry};
pub use paths::LorenaPaths;
pub use wm::CompositorKind;
