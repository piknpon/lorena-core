use std::env;

/// Compositor Wayland detectado por entorno.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompositorKind {
    Hyprland,
    Niri,
    Sway,
    Unknown,
}

impl CompositorKind {
    pub fn detect() -> Self {
        if env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
            return Self::Hyprland;
        }
        if env::var_os("NIRI_SOCKET").is_some() {
            return Self::Niri;
        }
        if env::var_os("SWAYSOCK").is_some() || env::var_os("I3SOCK").is_some() {
            return Self::Sway;
        }
        Self::Unknown
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hyprland => "hyprland",
            Self::Niri => "niri",
            Self::Sway => "sway",
            Self::Unknown => "unknown",
        }
    }
}
