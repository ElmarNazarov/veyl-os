use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Everything Veyl can do to the system. There is no "run a command" action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", content = "args", deny_unknown_fields)]
pub enum Action {
    /// Search Flathub for programs.
    #[serde(rename = "app.search")]
    AppSearch(AppSearchArgs),
    /// List installed programs, both Linux and Windows.
    #[serde(rename = "app.list")]
    AppList(NoArgs),
    /// Start an installed program.
    #[serde(rename = "app.launch")]
    AppLaunch(AppArgs),
    /// Install a program from Flathub for the current user.
    #[serde(rename = "app.install")]
    AppInstall(AppArgs),
    /// Remove an installed program. Its data is kept.
    #[serde(rename = "app.remove")]
    AppRemove(AppArgs),
    /// Run a Windows installer or program (.exe or .msi) in its own environment.
    #[serde(rename = "windows.install")]
    WindowsInstall(WindowsInstallArgs),
    /// Change how the desktop looks. Omitted fields stay as they are.
    #[serde(rename = "appearance.set")]
    AppearanceSet(AppearanceArgs),
    /// Change one desktop setting.
    #[serde(rename = "settings.set")]
    SettingsSet(Setting),
    /// Create a project folder.
    #[serde(rename = "project.create")]
    ProjectCreate(ProjectCreateArgs),
    /// Open a project.
    #[serde(rename = "project.open")]
    ProjectOpen(ProjectOpenArgs),
    /// Download a new version of Veyl. It starts after a restart.
    #[serde(rename = "system.update")]
    SystemUpdate(NoArgs),
    /// Go back to the previous version of Veyl. It starts after a restart.
    #[serde(rename = "system.rollback")]
    SystemRollback(NoArgs),
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoArgs {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AppSearchArgs {
    /// What to look for, for example "calculator".
    pub query: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AppArgs {
    /// Program identifier from `app.search` or `app.list`, for example "org.gnome.Calculator".
    pub app_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WindowsInstallArgs {
    /// Absolute path of the .exe or .msi file.
    pub path: String,
    /// Name shown to the user. Defaults to the file name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AppearanceArgs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<Theme>,
    /// Accent colour as "#RRGGBB".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glass: Option<Glass>,
    /// Absolute path of an image or a video (MP4, WebM), or "default".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wallpaper: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Glass {
    /// The shell picks by hardware and says what it picked.
    Auto,
    Solid,
    /// Without blur.
    Reduced,
    Balanced,
    Rich,
}

/// The closed list of settings an action may change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "key",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum Setting {
    DockLabels(DockLabels),
    DockAutohide(bool),
    /// Height of the dock at the bottom in pixels, 44 to 100. The default is 65.
    DockHeight(u16),
    /// Height of the bar at the top in pixels, 34 to 64. The default is 42.
    BarHeight(u16),
    /// How clear the glass is in percent: 0 is opaque, 100 has no tint at all. Null
    /// lets the shell choose what keeps text readable on the wallpaper.
    GlassClarity(Option<u8>),
    /// Keep the piece in the middle of the bar when nothing happens.
    IslandAlways(bool),
    /// Open the middle of the bar into a card when an agent has finished.
    AgentCards(bool),
    /// The same for notifications of programs. Without it they are one line there.
    NotificationCards(bool),
    /// Where the icons of programs in the background are.
    TrayIcons(TrayIcons),
    DoNotDisturb(bool),
    ReducedMotion(bool),
    Language(Language),
    /// Application identifiers in dock order.
    DockPinned(Vec<String>),
    /// Minutes without input before the screen locks, up to 240. 0 means never.
    IdleLockMinutes(u16),
    /// Minutes without input before the screen turns off, up to 240. 0 means never.
    IdleScreenOffMinutes(u16),
    /// Neither lock nor turn off while a video plays.
    IdleKeepAwake(bool),
    NightLight(NightLight),
    /// Start of the night for the schedule, "HH:MM".
    NightLightFrom(String),
    /// End of the night for the schedule, "HH:MM".
    NightLightTo(String),
    /// Colour temperature of the night light, 2500 to 6000 K. Lower is warmer.
    NightLightKelvin(u16),
    /// Screens with a chosen size or resolution. The others keep the automatic one.
    Displays(Vec<Display>),
    /// Bar and dock on the main screen only instead of on every screen.
    PanelsOnMain(bool),
    /// XKB layout codes in switching order, for example ["us", "ru"]. One to four.
    KeyboardLayouts(Vec<String>),
    KeyboardSwitch(KeyboardSwitch),
    /// Holding the thumb button of a Logitech MX Master and moving the mouse switches
    /// desktops and full-screen programs.
    MouseGestures(bool),
    /// Saved looks of the RGB lights, set through OpenRGB. Up to 32.
    LightingProfiles(Vec<LightingProfile>),
    /// The profile applied when the session starts. Null applies none, so the lights
    /// stay as the hardware keeps them.
    LightingLogin(Option<String>),
    /// Keep what was copied, so that Super+V can bring it back. Off also forgets it.
    ClipboardHistory(bool),
}

impl Setting {
    pub fn key(&self) -> &'static str {
        match self {
            Self::DockLabels(_) => "dock_labels",
            Self::DockAutohide(_) => "dock_autohide",
            Self::DockHeight(_) => "dock_height",
            Self::BarHeight(_) => "bar_height",
            Self::GlassClarity(_) => "glass_clarity",
            Self::IslandAlways(_) => "island_always",
            Self::AgentCards(_) => "agent_cards",
            Self::NotificationCards(_) => "notification_cards",
            Self::TrayIcons(_) => "tray_icons",
            Self::DoNotDisturb(_) => "do_not_disturb",
            Self::ReducedMotion(_) => "reduced_motion",
            Self::Language(_) => "language",
            Self::DockPinned(_) => "dock_pinned",
            Self::IdleLockMinutes(_) => "idle_lock_minutes",
            Self::IdleScreenOffMinutes(_) => "idle_screen_off_minutes",
            Self::IdleKeepAwake(_) => "idle_keep_awake",
            Self::NightLight(_) => "night_light",
            Self::NightLightFrom(_) => "night_light_from",
            Self::NightLightTo(_) => "night_light_to",
            Self::NightLightKelvin(_) => "night_light_kelvin",
            Self::Displays(_) => "displays",
            Self::PanelsOnMain(_) => "panels_on_main",
            Self::KeyboardLayouts(_) => "keyboard_layouts",
            Self::KeyboardSwitch(_) => "keyboard_switch",
            Self::MouseGestures(_) => "mouse_gestures",
            Self::LightingProfiles(_) => "lighting_profiles",
            Self::LightingLogin(_) => "lighting_login",
            Self::ClipboardHistory(_) => "clipboard_history",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DockLabels {
    Never,
    /// The programs with open windows; `active` is the name it had before.
    #[serde(alias = "active")]
    Open,
    Always,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TrayIcons {
    /// Behind an arrow in the bar.
    Menu,
    Bar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    Ru,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NightLight {
    Off,
    On,
    Schedule,
}

/// Keys that switch to the next keyboard layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum KeyboardSwitch {
    AltShift,
    CtrlShift,
    Caps,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Display {
    /// Connector name, for example "eDP-1".
    pub name: String,
    /// Size of everything on the screen in percent, 100 to 300.
    pub scale: u16,
    /// Resolution and refresh rate, for example "1920x1080@60.000".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    /// Left top corner among the other screens, in the units left after scaling.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<Position>,
    /// Clockwise in degrees: 0, 90, 180 or 270.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rotation: u16,
    #[serde(default, skip_serializing_if = "is_false")]
    pub off: bool,
    /// The session starts on this screen.
    #[serde(default, skip_serializing_if = "is_false")]
    pub main: bool,
}

/// A named look of the lights: one choice per device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LightingProfile {
    pub name: String,
    pub devices: Vec<LightingChoice>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LightingChoice {
    /// The name OpenRGB gives the device, for example "Gigabyte RGB Fusion 2 USB".
    pub device: String,
    /// One of the modes of the device as OpenRGB names it, for example "Static".
    pub mode: String,
    /// "RRGGBB", for the modes that take a colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// 0 to 100 percent, for the modes that take a brightness.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brightness: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Position {
    pub x: i32,
    pub y: i32,
}

fn is_zero(n: &u16) -> bool {
    *n == 0
}

fn is_false(b: &bool) -> bool {
    !b
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProjectCreateArgs {
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProjectOpenArgs {
    pub project_id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Policy {
    /// Runs at once and is recorded.
    Automatic,
    /// Runs only after the user confirms these exact arguments.
    Confirm,
}

impl Action {
    pub fn policy(&self) -> Policy {
        match self {
            Self::AppSearch(_)
            | Self::AppList(_)
            | Self::AppLaunch(_)
            | Self::AppInstall(_)
            | Self::AppearanceSet(_)
            | Self::SettingsSet(_)
            | Self::ProjectCreate(_)
            | Self::ProjectOpen(_) => Policy::Automatic,
            Self::AppRemove(_)
            | Self::WindowsInstall(_)
            | Self::SystemUpdate(_)
            | Self::SystemRollback(_) => Policy::Confirm,
        }
    }

    /// Identifies the exact action a user confirmed.
    pub fn hash(&self) -> String {
        // Field order is fixed by the struct definitions, so this is stable.
        let json = serde_json::to_vec(self).expect("an action always serialises");
        Sha256::digest(json)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }
}
