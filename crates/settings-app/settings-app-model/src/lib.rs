//! The Settings app's pure model: which schemas exist, which pages and sections they make, which
//! control draws each key, and what a search finds. No I/O, no renderer, no runtime: the schemas
//! come scanned (`settings-app-files` reads the folders), and [`admit_scans`] checks them.
#![expect(
    missing_docs,
    reason = "lints baseline: this crate documents its public items when its domain is refactored (plan phases 3-7)"
)]

mod absence;
mod accounts;
mod advanced;
mod arrival;
mod assistant;
mod bluetooth;
mod catalogue;
mod config_file;
mod control;
mod described;
mod discovery;
mod displays;
mod entry;
mod extensions;
pub mod external;
mod file_uri;
mod hot_corners;
mod layout;
mod live;
mod navigation;
mod notice;
#[cfg(test)]
mod notice_tests;
mod origin;
mod page;
mod page_kind;
mod page_traits;
mod person;
mod picture_add;
mod privacy;
mod range;
mod rows;
mod screen_sharing;
mod search;
mod shortcuts;
mod sidebar_group;
mod spaces;
mod style_notes;
mod text_form;
mod updates;
mod wallpaper;
mod warning;
mod wifi;
mod words;
mod work;

pub use absence::Absence;
pub use accounts::{
    ACCOUNTS_SETUP_SLUG, Account, AccountExpiry, AccountKey, AccountPermission, AccountProvider,
    AccountSegment, AccountService, AccountStatus, AccountSync, AccountTarget, AccountsEffect,
    AccountsInput, AccountsNotice, AccountsPane, AccountsReady, AccountsState, AddEnd, Ask,
    Attention, CalendarDay, ClientText, ClientValue, DatasetName, GrantDecision, GrantScope,
    GrantSentence, HoldCounts, HoldEffect, HoldInput, Holds, ModuleId, ModuleRow, Reads, ReauthEnd,
    RemovalQuestion, SetupAction, SetupAvailability, SignInClient, SignOutEnd, SignedIn, Source,
    Sources, StorageQuota, SyncAdd, SyncBook, SyncHold, SyncNowEnd, SyncStatus,
    accounts_row_is_valued, accounts_setup_offer, accounts_step, hold_step, signed_in,
};
pub use advanced::advanced_name;
pub use arrival::{Arrival, arrival};
pub use assistant::{
    AGENT_KEY, AGENTS_MAX, ASSISTANT_SLUG, AgentChoice, AgentsState, agent_choices_of,
    assistant_page, chosen_agent,
};
pub use bluetooth::{
    BLUETOOTH_SLUG, BatteryLevel, BtAddress, BtAsking, BtDevice, BtDeviceWire, BtEffect, BtInput,
    BtKind, BtLink, BtReady, BtState, BtStatus, PairingAnswer, PairingAsk, PairingCode,
    PairingQuestion, bluetooth_page, bluetooth_step, bt_change_matters, bt_device_of,
    is_under_adapter,
};
pub use catalogue::{Catalogue, FileSpec, PageModel, SectionModel};
pub use config_file::ConfigFile;
pub use control::{Control, FileOnly};
pub use described::Described;
pub use discovery::{Discovery, ProgramSchema, admit_scans};
pub use displays::{
    ArrangeSide, Brightness, BrightnessList, DISPLAYS_SLUG, DisplayChange, DisplayEdit,
    DisplayMode, DisplayPosition, DisplayRotation, DisplaysEffect, DisplaysInput, DisplaysReady,
    DisplaysState, DisplaysStatus, LooksLike, Millimetres, Monitor, OutputId, PixelSize,
    RefreshMilliHz, ScaleMilli, default_scale, displays_page, displays_step, looks_like, mode_at,
    mode_sizes, native_size, place_beside, side_of,
};
pub use entry::KeyEntry;
pub use extensions::{
    EXTENSIONS_SLUG, ExtensionGroup, ExtensionKind, ExtensionList, ExtensionRow, ExtensionStanding,
    ExtensionTrouble, InstalledExtensions, Offer, Offers, extensions_page, stray_word,
};
pub use file_uri::path_of_file_uri;
pub use hot_corners::{
    Corner, CornerAsk, CornerChoice, CornerMenuLine, HOT_CORNERS_CONTROL, HotActionChoice,
    HotActionGroup, HotAddFault, HotApp, HotBinding, HotDesk, HotDo, HotItem, HotKeys, HotKnown,
    HotModifier, HotOpenForm, HotOpenKind, HotPicked, HotShown, action_groups, actions_of,
    actions_of_all, add_row, apps_matching, binding_for, bindings_of, command_binding,
    corner_admits, corner_menu, corner_picked, corner_shown, corner_value, remove_row, shown_rows,
    web_address, with_binding,
};
pub use layout::{Block, advanced_sections, basic_sections, blocks};
pub use live::Live;
pub use navigation::{landing, opening_page, visible_pages};
pub use notice::{Inbox, Notice, Outbox, Receiver, WindowGoneError, inbox};
pub use origin::{OriginRule, SchemaOrigin};
pub use page::PageSlug;
pub use page_kind::PageKind;
pub use page_traits::{Body, LivePane, PageTraits};
pub use person::{Person, passwd_name};
pub use picture_add::AddOutcome;
pub use privacy::{
    ALLOWED_WORD, CellKind, DENIED_WORD, DesktopApp, EntryVisibility, PowerCell, PowerStanding,
    PrivacyEffect, PrivacyInput, PrivacyPane, PrivacyPower, PrivacyProgram, PrivacyReady,
    PrivacyState, ProgramBook, ProgramLook, ProgramSubject, SubjectKind, privacy_step,
};
pub use range::{Number, Range};
pub use rows::Columns;
pub use screen_sharing::{
    APP_ID_MAX, GRANTS_MAX, ScreenGrant, ScreenGrantRow, ScreenSharingEffect, ScreenSharingInput,
    ScreenSharingReady, ScreenSharingState, ShareLength, allow_candidates, screen_grants_of,
    screen_sharing_step,
};
pub use search::{Found, Hit, Rank, Search, search};
/// Whether an agent may set a key: the UI kit's own type, carried by each `KeySpec`.
pub use settings_types::schema::AgentSetting;
pub use shortcuts::{
    KeymapLayer, KeymapText, KeymapTexts, MachineLayer, Origin, ReplaceQuestion, ShortcutGroup,
    ShortcutProblem, ShortcutRow, ShortcutSection, ShortcutsEffect, ShortcutsInput, ShortcutsState,
    desktop_keymap, replace_question, shortcuts_step,
};
pub use sidebar_group::{SidebarGroup, sidebar_groups};
pub use spaces::{
    RemovalAsk, RemovalStage, SpaceKey, SpaceRow, SpacesEffect, SpacesInput, SpacesReady,
    SpacesState, spaces_step,
};
pub use style_notes::{NoteRow, StyleFile, StyleNote, StyleNotes, StyleOwner};
pub use text_form::{TextFault, show_value};
pub use updates::{
    ByteCount, Checked, Downloaded, Permille, ProblemKind, ReleaseNotes, UnixSeconds, UpdateAction,
    UpdateMeter, UpdateOffer, UpdatePhase, UpdateStanding, UpdateStatus, UpdateVersion, UpdateWire,
    UpdatesEffect, UpdatesInput, UpdatesNotice, UpdatesPage, UpdatesReady, UpdatesShown,
    UpdatesState, updates_shown, updates_step,
};
pub use wallpaper::{
    Picture, PictureFrom, PictureMark, PictureSections, PictureTile, current_place, is_picture,
    picture_sections,
};
pub use warning::{StaleReason, Warning};
pub use wifi::{
    AccessPoint, AskKind, AskStanding, HiddenForm, HiddenLogin, HiddenNetwork, HiddenSecurity,
    JoinFailure, JoinSecret, JoinVerdict, NetworkLink, Passphrase, PasswordAsk, SignalBars,
    SignalStrength, Ssid, WIFI_SLUG, WifiAsking, WifiConnection, WifiEffect, WifiInput, WifiLogin,
    WifiNetwork, WifiRadio, WifiReady, WifiSecurity, WifiSetting, WifiSettingGroup, WifiState,
    WifiStatus, WifiVisibility, WifiWire, connection_for, join_verdict, wifi_link_of, wifi_page,
    wifi_security_of, wifi_step,
};
pub use words::{humanize, word_label};
pub use work::Work;
