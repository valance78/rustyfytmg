//! Data model shared by the Windows backend, the demo backend and the UI.

use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum UiVariant {
    Classic,
    Fluent,
    Dashboard,
    Compact,
    Sidebar,
    Focus,
}

impl UiVariant {
    pub const ALL: [UiVariant; 6] = [
        UiVariant::Classic,
        UiVariant::Fluent,
        UiVariant::Dashboard,
        UiVariant::Compact,
        UiVariant::Sidebar,
        UiVariant::Focus,
    ];

    pub fn id(self) -> &'static str {
        match self {
            UiVariant::Classic => "classic",
            UiVariant::Fluent => "fluent",
            UiVariant::Dashboard => "dashboard",
            UiVariant::Compact => "compact",
            UiVariant::Sidebar => "sidebar",
            UiVariant::Focus => "focus",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            UiVariant::Classic => "Classic",
            UiVariant::Fluent => "Fluent",
            UiVariant::Dashboard => "Dashboard",
            UiVariant::Compact => "Compact",
            UiVariant::Sidebar => "Sidebar",
            UiVariant::Focus => "Focus",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            UiVariant::Classic => "Dense, familiar Windows-style layout with a menu bar and tabs.",
            UiVariant::Fluent => "Windows 11 look: rounded cards, soft surfaces and pill tabs.",
            UiVariant::Dashboard => "Dark control room with a left rail and large resource tiles.",
            UiVariant::Compact => "Maximum data density for small screens and large process lists.",
            UiVariant::Sidebar => "Slate sidebar navigation with teal accents and roomy tables.",
            UiVariant::Focus => "Light, airy layout with large graphs and calm typography.",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        let id = id.trim().to_ascii_lowercase();
        Self::ALL.into_iter().find(|v| v.id() == id)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Page {
    Processes,
    Performance,
    AppHistory,
    Startup,
    Users,
    Details,
    Services,
    Settings,
}

impl Page {
    pub const ALL: [Page; 8] = [
        Page::Processes,
        Page::Performance,
        Page::AppHistory,
        Page::Startup,
        Page::Users,
        Page::Details,
        Page::Services,
        Page::Settings,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Page::Processes => "processes",
            Page::Performance => "performance",
            Page::AppHistory => "app-history",
            Page::Startup => "startup",
            Page::Users => "users",
            Page::Details => "details",
            Page::Services => "services",
            Page::Settings => "settings",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Page::Processes => "Processes",
            Page::Performance => "Performance",
            Page::AppHistory => "App history",
            Page::Startup => "Startup apps",
            Page::Users => "Users",
            Page::Details => "Details",
            Page::Services => "Services",
            Page::Settings => "Settings",
        }
    }

    /// Short label used by the Compact style tab strip.
    pub fn short_label(self) -> &'static str {
        match self {
            Page::Processes => "Processes",
            Page::Performance => "Performance",
            Page::AppHistory => "History",
            Page::Startup => "Startup",
            Page::Users => "Users",
            Page::Details => "Details",
            Page::Services => "Services",
            Page::Settings => "Settings",
        }
    }

    /// Single ASCII glyph used by sidebar layouts (default egui fonts cover ASCII).
    pub fn glyph(self) -> &'static str {
        match self {
            Page::Processes => "P",
            Page::Performance => "%",
            Page::AppHistory => "H",
            Page::Startup => "S",
            Page::Users => "U",
            Page::Details => "D",
            Page::Services => "G",
            Page::Settings => "*",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        let id = id.trim().to_ascii_lowercase();
        Self::ALL.into_iter().find(|p| p.id() == id)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UpdateSpeed {
    High,
    Normal,
    Low,
    Paused,
}

impl UpdateSpeed {
    pub const ALL: [UpdateSpeed; 4] = [
        UpdateSpeed::High,
        UpdateSpeed::Normal,
        UpdateSpeed::Low,
        UpdateSpeed::Paused,
    ];

    pub fn id(self) -> &'static str {
        match self {
            UpdateSpeed::High => "high",
            UpdateSpeed::Normal => "normal",
            UpdateSpeed::Low => "low",
            UpdateSpeed::Paused => "paused",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            UpdateSpeed::High => "High",
            UpdateSpeed::Normal => "Normal",
            UpdateSpeed::Low => "Low",
            UpdateSpeed::Paused => "Paused",
        }
    }

    pub fn interval_ms(self) -> u64 {
        match self {
            UpdateSpeed::High => 500,
            UpdateSpeed::Normal => 1_000,
            UpdateSpeed::Low => 2_000,
            UpdateSpeed::Paused => 0,
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        let id = id.trim().to_ascii_lowercase();
        Self::ALL.into_iter().find(|s| s.id() == id)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Priority {
    Idle,
    BelowNormal,
    Normal,
    AboveNormal,
    High,
    Realtime,
    Unknown,
}

impl Priority {
    pub const ALL: [Priority; 6] = [
        Priority::Idle,
        Priority::BelowNormal,
        Priority::Normal,
        Priority::AboveNormal,
        Priority::High,
        Priority::Realtime,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Priority::Idle => "Low",
            Priority::BelowNormal => "Below normal",
            Priority::Normal => "Normal",
            Priority::AboveNormal => "Above normal",
            Priority::High => "High",
            Priority::Realtime => "Realtime",
            Priority::Unknown => "Unknown",
        }
    }

    pub fn full_label(self) -> &'static str {
        match self {
            Priority::Idle => "Low (Idle)",
            Priority::BelowNormal => "Below normal",
            Priority::Normal => "Normal",
            Priority::AboveNormal => "Above normal",
            Priority::High => "High",
            Priority::Realtime => "Realtime",
            Priority::Unknown => "Unknown",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProcessStatus {
    Running,
    NotResponding,
}

impl ProcessStatus {
    pub fn label(self) -> &'static str {
        match self {
            ProcessStatus::Running => "Running",
            ProcessStatus::NotResponding => "Not responding",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ProcessInfo {
    pub pid: u32,
    pub parent_pid: u32,
    pub name: String,
    pub title: String,
    pub path: String,
    pub description: String,
    pub publisher: String,
    pub user: String,
    pub user_full: String,
    pub session_id: u32,
    pub is_app: bool,
    pub hwnd: i64,
    pub status: ProcessStatus,
    /// Percent of total CPU capacity (all logical processors).
    pub cpu: f32,
    /// Current working set, bytes.
    pub memory: u64,
    /// Private (commit) bytes.
    pub private_bytes: u64,
    pub disk_read_bps: u64,
    pub disk_write_bps: u64,
    pub network_bps: u64,
    pub gpu: f32,
    pub gpu_memory: u64,
    pub threads: u32,
    pub handles: u32,
    pub priority: Priority,
    pub start_time_unix: u64,
    pub cpu_time_secs: f64,
    pub io_read_bytes: u64,
    pub io_write_bytes: u64,
    pub affinity_mask: u64,
    pub is_efficiency: bool,
    pub is_elevated: bool,
}

impl ProcessInfo {
    pub fn disk_bps(&self) -> u64 {
        self.disk_read_bps.saturating_add(self.disk_write_bps)
    }

    pub fn display_name(&self) -> &str {
        if self.title.is_empty() {
            &self.name
        } else {
            &self.title
        }
    }

    pub fn best_label(&self) -> String {
        if !self.description.is_empty() {
            self.description.clone()
        } else if !self.title.is_empty() {
            self.title.clone()
        } else {
            self.name.clone()
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct DiskPerf {
    pub name: String,
    pub label: String,
    pub active_pct: f32,
    pub read_bps: f64,
    pub write_bps: f64,
    pub total_bytes: u64,
    pub free_bytes: u64,
}

#[derive(Clone, Debug, Default)]
pub struct VolumeInfo {
    pub mount: String,
    pub label: String,
    pub fs: String,
    pub total_bytes: u64,
    pub free_bytes: u64,
}

#[derive(Clone, Debug, Default)]
pub struct GpuInfo {
    pub name: String,
    pub utilization: f32,
    pub dedicated_used: u64,
    pub shared_used: u64,
}

#[derive(Clone, Debug, Default)]
pub struct NetworkInfo {
    pub name: String,
    pub description: String,
    pub received_bps: f64,
    pub sent_bps: f64,
    pub link_speed_bps: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ServiceState {
    Stopped,
    StartPending,
    StopPending,
    Running,
    ContinuePending,
    PausePending,
    Paused,
    Unknown,
}

impl ServiceState {
    pub fn from_raw(v: u32) -> Self {
        match v {
            1 => ServiceState::Stopped,
            2 => ServiceState::StartPending,
            3 => ServiceState::StopPending,
            4 => ServiceState::Running,
            5 => ServiceState::ContinuePending,
            6 => ServiceState::PausePending,
            7 => ServiceState::Paused,
            _ => ServiceState::Unknown,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ServiceState::Stopped => "Stopped",
            ServiceState::StartPending => "Starting",
            ServiceState::StopPending => "Stopping",
            ServiceState::Running => "Running",
            ServiceState::ContinuePending => "Resuming",
            ServiceState::PausePending => "Pausing",
            ServiceState::Paused => "Paused",
            ServiceState::Unknown => "Unknown",
        }
    }

    pub fn is_busy(self) -> bool {
        matches!(
            self,
            ServiceState::StartPending
                | ServiceState::StopPending
                | ServiceState::ContinuePending
                | ServiceState::PausePending
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ServiceStartType {
    Boot,
    System,
    Automatic,
    Manual,
    Disabled,
    Unknown,
}

impl ServiceStartType {
    pub fn from_raw(v: u32) -> Self {
        match v {
            0 => ServiceStartType::Boot,
            1 => ServiceStartType::System,
            2 => ServiceStartType::Automatic,
            3 => ServiceStartType::Manual,
            4 => ServiceStartType::Disabled,
            _ => ServiceStartType::Unknown,
        }
    }

    pub fn raw(self) -> u32 {
        match self {
            ServiceStartType::Boot => 0,
            ServiceStartType::System => 1,
            ServiceStartType::Automatic => 2,
            ServiceStartType::Manual => 3,
            ServiceStartType::Disabled => 4,
            ServiceStartType::Unknown => 3,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ServiceStartType::Boot => "Boot",
            ServiceStartType::System => "System",
            ServiceStartType::Automatic => "Automatic",
            ServiceStartType::Manual => "Manual",
            ServiceStartType::Disabled => "Disabled",
            ServiceStartType::Unknown => "Unknown",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ServiceInfo {
    pub name: String,
    pub display_name: String,
    pub description: String,
    pub state: ServiceState,
    pub start_type: ServiceStartType,
    pub pid: u32,
    pub account: String,
    pub path: String,
}

impl ServiceInfo {
    pub fn sorted_name(&self) -> &str {
        if self.display_name.is_empty() {
            &self.name
        } else {
            &self.display_name
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ServiceAction {
    Start,
    Stop,
    Restart,
    Pause,
    Resume,
}

impl ServiceAction {
    pub fn verb(self) -> &'static str {
        match self {
            ServiceAction::Start => "start",
            ServiceAction::Stop => "stop",
            ServiceAction::Restart => "restart",
            ServiceAction::Pause => "pause",
            ServiceAction::Resume => "resume",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StartupSource {
    RegistryHkcu,
    RegistryHklm,
    RegistryHklmWow64,
    StartupFolderUser,
    StartupFolderCommon,
}

impl StartupSource {
    pub fn label(self) -> &'static str {
        match self {
            StartupSource::RegistryHkcu => "Registry (current user)",
            StartupSource::RegistryHklm => "Registry (all users)",
            StartupSource::RegistryHklmWow64 => "Registry (32-bit, all users)",
            StartupSource::StartupFolderUser => "Startup folder (current user)",
            StartupSource::StartupFolderCommon => "Startup folder (all users)",
        }
    }

    pub fn is_machine_wide(self) -> bool {
        matches!(
            self,
            StartupSource::RegistryHklm
                | StartupSource::RegistryHklmWow64
                | StartupSource::StartupFolderCommon
        )
    }
}

#[derive(Clone, Debug)]
pub struct StartupEntry {
    pub id: String,
    pub name: String,
    pub command: String,
    pub location: String,
    pub publisher: String,
    pub enabled: bool,
    pub impact: &'static str,
    pub source: StartupSource,
    /// Executable extracted from the command, or the shortcut path.
    pub target_path: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SessionState {
    Active,
    Connected,
    ConnectQuery,
    Shadow,
    Disconnected,
    Idle,
    Listen,
    Reset,
    Down,
    Init,
    Unknown,
}

impl SessionState {
    pub fn from_raw(v: u32) -> Self {
        match v {
            0 => SessionState::Active,
            1 => SessionState::Connected,
            2 => SessionState::ConnectQuery,
            3 => SessionState::Shadow,
            4 => SessionState::Disconnected,
            5 => SessionState::Idle,
            6 => SessionState::Listen,
            7 => SessionState::Reset,
            8 => SessionState::Down,
            9 => SessionState::Init,
            _ => SessionState::Unknown,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SessionState::Active => "Active",
            SessionState::Connected => "Connected",
            SessionState::ConnectQuery => "Connect query",
            SessionState::Shadow => "Shadow",
            SessionState::Disconnected => "Disconnected",
            SessionState::Idle => "Idle",
            SessionState::Listen => "Listen",
            SessionState::Reset => "Reset",
            SessionState::Down => "Down",
            SessionState::Init => "Init",
            SessionState::Unknown => "Unknown",
        }
    }
}

#[derive(Clone, Debug)]
pub struct UserSession {
    pub session_id: u32,
    pub user: String,
    pub domain: String,
    pub state: SessionState,
    pub name: String,
    pub cpu: f32,
    pub memory: u64,
    pub disk_bps: u64,
    pub processes: u32,
}

impl UserSession {
    pub fn full_user(&self) -> String {
        if self.domain.is_empty() {
            self.user.clone()
        } else {
            format!("{}\\{}", self.domain, self.user)
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct AppHistoryEntry {
    pub key: String,
    pub name: String,
    pub publisher: String,
    pub path: String,
    pub cpu_time_secs: f64,
    pub peak_memory: u64,
    pub disk_bytes: u64,
    pub first_seen_unix: u64,
    pub last_seen_unix: u64,
    pub running: bool,
    pub current_pid: Option<u32>,
    pub hwnd: i64,
}

#[derive(Clone, Debug, Default)]
pub struct Notice {
    pub seq: u64,
    pub text: String,
    pub error: bool,
}

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub seq: u64,
    /// Unix time in milliseconds when the sample was collected.
    pub collected_ms: u128,
    pub uptime_secs: u64,
    pub hostname: String,
    pub os_name: String,
    pub cpu_name: String,
    pub cpu_base_mhz: u32,
    pub logical_cpus: usize,
    pub physical_cores: usize,
    pub sockets: usize,
    pub virtualization: Option<bool>,
    pub cpu_total: f32,
    pub per_core: Vec<f32>,
    pub memory_total: u64,
    pub memory_avail: u64,
    pub memory_used: u64,
    pub commit_total: u64,
    pub commit_limit: u64,
    pub cached_bytes: u64,
    pub paged_pool: u64,
    pub nonpaged_pool: u64,
    pub page_size: u64,
    pub disks: Vec<DiskPerf>,
    pub volumes: Vec<VolumeInfo>,
    pub gpus: Vec<GpuInfo>,
    pub networks: Vec<NetworkInfo>,
    pub processes: Vec<ProcessInfo>,
    pub services: Vec<ServiceInfo>,
    pub startup: Vec<StartupEntry>,
    pub users: Vec<UserSession>,
    pub app_history: Vec<AppHistoryEntry>,
    pub current_session_id: u32,
    pub is_elevated: bool,
    pub notice: Option<Notice>,
    pub demo: bool,
}

impl Default for Snapshot {
    fn default() -> Self {
        Self {
            seq: 0,
            collected_ms: 0,
            uptime_secs: 0,
            hostname: String::new(),
            os_name: "Windows".to_string(),
            cpu_name: "CPU".to_string(),
            cpu_base_mhz: 0,
            logical_cpus: 0,
            physical_cores: 0,
            sockets: 0,
            virtualization: None,
            cpu_total: 0.0,
            per_core: Vec::new(),
            memory_total: 0,
            memory_avail: 0,
            memory_used: 0,
            commit_total: 0,
            commit_limit: 0,
            cached_bytes: 0,
            paged_pool: 0,
            nonpaged_pool: 0,
            page_size: 0,
            disks: Vec::new(),
            volumes: Vec::new(),
            gpus: Vec::new(),
            networks: Vec::new(),
            processes: Vec::new(),
            services: Vec::new(),
            startup: Vec::new(),
            users: Vec::new(),
            app_history: Vec::new(),
            current_session_id: 0,
            is_elevated: false,
            notice: None,
            demo: false,
        }
    }
}

impl Snapshot {
    pub fn memory_used_pct(&self) -> f32 {
        if self.memory_total == 0 {
            0.0
        } else {
            (self.memory_used as f64 / self.memory_total as f64 * 100.0) as f32
        }
    }

    pub fn total_network(&self) -> (f64, f64) {
        self.networks.iter().fold((0.0, 0.0), |(rx, tx), n| {
            (rx + n.received_bps, tx + n.sent_bps)
        })
    }

    pub fn total_disk(&self) -> (f64, f64) {
        self.disks
            .iter()
            .filter(|d| d.label != "Total")
            .fold((0.0, 0.0), |(r, w), d| (r + d.read_bps, w + d.write_bps))
    }

    pub fn gpu_utilization(&self) -> f32 {
        self.gpus
            .iter()
            .map(|g| g.utilization)
            .fold(0.0_f32, f32::max)
    }

    pub fn gpu_memory_used(&self) -> u64 {
        self.gpus.iter().map(|g| g.dedicated_used + g.shared_used).sum()
    }

    pub fn process_by_pid(&self, pid: u32) -> Option<&ProcessInfo> {
        self.processes.iter().find(|p| p.pid == pid)
    }

    pub fn details_match(&self, pid: u32) -> Option<&ServiceInfo> {
        self.services.iter().find(|s| s.pid == pid && pid != 0)
    }
}

/// Command sent from the UI to the background sampler thread.
#[derive(Clone, Debug)]
pub enum Command {
    Refresh,
    SetSpeed { interval_ms: u64, paused: bool },
    Action(Action),
}

#[derive(Clone, Debug)]
pub enum Action {
    EndTask { pid: u32, hwnd: i64, name: String },
    EndProcess { pid: u32, name: String },
    EndProcessTree { pid: u32, name: String },
    SetPriority { pid: u32, priority: Priority },
    SetAffinity { pid: u32, mask: u64 },
    SetEfficiency { pid: u32, enabled: bool },
    CreateDump { pid: u32, name: String },
    SwitchTo { hwnd: i64 },
    OpenLocation { path: String, label: String },
    RunNewTask { command: String, admin: bool },
    ToggleStartup { id: String, enable: bool },
    ServiceAction { name: String, action: ServiceAction },
    SetServiceStartType { name: String, start_type: ServiceStartType },
    SignOffSession { id: u32, user: String },
    DisconnectSession { id: u32, user: String },
    OpenServicesConsole,
    ClearAppHistory,
}

impl fmt::Display for Priority {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.full_label())
    }
}
