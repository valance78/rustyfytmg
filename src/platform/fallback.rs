//! Deterministic demo backend used on non-Windows systems.
//!
//! It lets contributors preview all six UI styles and every page without
//! Windows APIs. The UI marks this data with a "Demo data" banner.

use crate::model::*;
use crate::platform::Backend;
use std::collections::{HashMap, HashSet};
use std::time::Instant;

const GIB: u64 = 1024 * 1024 * 1024;

#[derive(Clone)]
struct DemoProc {
    pid: u32,
    parent_pid: u32,
    name: String,
    title: String,
    path: String,
    description: String,
    publisher: String,
    base_cpu: f32,
    amp: f32,
    phase: f32,
    memory_mb: u64,
    disk_kb: u64,
    gpu: f32,
    session_id: u32,
    priority: Priority,
    is_elevated: bool,
}

fn dp(
    pid: u32,
    parent_pid: u32,
    name: &str,
    title: &str,
    path: &str,
    description: &str,
    publisher: &str,
    base_cpu: f32,
    amp: f32,
    phase: f32,
    memory_mb: u64,
    disk_kb: u64,
    gpu: f32,
    session_id: u32,
    priority: Priority,
) -> DemoProc {
    DemoProc {
        pid,
        parent_pid,
        name: name.to_string(),
        title: title.to_string(),
        path: path.to_string(),
        description: description.to_string(),
        publisher: publisher.to_string(),
        base_cpu,
        amp,
        phase,
        memory_mb,
        disk_kb,
        gpu,
        session_id,
        priority,
        is_elevated: false,
    }
}

fn demo_process_templates() -> Vec<DemoProc> {
    vec![
        dp(0, 0, "System Idle Process", "", "", "System Idle Process", "Microsoft Corporation", 76.0, 4.0, 0.0, 8, 0, 0.0, 0, Priority::Idle),
        dp(4, 0, "System", "", "", "NT Kernel & System", "Microsoft Corporation", 0.6, 0.2, 0.4, 28, 18, 0.0, 0, Priority::Normal),
        dp(96, 4, "Registry", "", "", "Registry", "Microsoft Corporation", 0.0, 0.0, 0.0, 74, 0, 0.0, 0, Priority::Normal),
        dp(188, 4, "Memory Compression", "", "", "Memory Compression", "Microsoft Corporation", 0.3, 0.1, 1.1, 412, 0, 0.0, 0, Priority::Normal),
        dp(236, 4, "Secure System", "", "", "Secure System", "Microsoft Corporation", 0.0, 0.0, 0.0, 42, 0, 0.0, 0, Priority::Normal),
        dp(412, 4, "smss.exe", "", "", "Windows Session Manager", "Microsoft Corporation", 0.0, 0.0, 2.0, 2, 0, 0.0, 0, Priority::Normal),
        dp(648, 412, "csrss.exe", "", "", "Client Server Runtime Process", "Microsoft Corporation", 0.1, 0.05, 2.4, 5, 0, 0.0, 1, Priority::High),
        dp(712, 412, "wininit.exe", "", "", "Windows Start-Up Application", "Microsoft Corporation", 0.0, 0.0, 2.8, 6, 0, 0.0, 0, Priority::High),
        dp(760, 712, "services.exe", "", "", "Services and Controller app", "Microsoft Corporation", 0.1, 0.05, 3.1, 12, 4, 0.0, 0, Priority::Normal),
        dp(812, 712, "lsass.exe", "", "", "Local Security Authority Process", "Microsoft Corporation", 0.2, 0.1, 3.5, 34, 2, 0.0, 0, Priority::Normal),
        dp(916, 760, "svchost.exe", "", r"C:\Windows\System32\svchost.exe", "Host Process for Windows Services", "Microsoft Corporation", 0.7, 0.3, 4.0, 96, 12, 0.0, 0, Priority::Normal),
        dp(1040, 760, "svchost.exe", "", r"C:\Windows\System32\svchost.exe", "Host Process for Windows Services", "Microsoft Corporation", 0.4, 0.15, 4.4, 64, 5, 0.0, 0, Priority::Normal),
        dp(1188, 760, "svchost.exe", "", r"C:\Windows\System32\svchost.exe", "Host Process for Windows Services", "Microsoft Corporation", 1.6, 0.7, 4.9, 178, 36, 0.0, 0, Priority::Normal),
        dp(1244, 760, "svchost.exe", "", r"C:\Windows\System32\svchost.exe", "Host Process for Windows Services", "Microsoft Corporation", 0.3, 0.1, 5.2, 44, 2, 0.0, 0, Priority::Normal),
        dp(1320, 760, "spoolsv.exe", "", r"C:\Windows\System32\spoolsv.exe", "Spooler SubSystem App", "Microsoft Corporation", 0.1, 0.05, 5.6, 28, 1, 0.0, 0, Priority::Normal),
        dp(1488, 760, "MsMpEng.exe", "", r"C:\Program Files\Windows Defender\MsMpEng.exe", "Antimalware Service Executable", "Microsoft Corporation", 1.9, 1.5, 6.0, 286, 48, 0.0, 0, Priority::Normal),
        dp(1128, 760, "WmiPrvSE.exe", "", r"C:\Windows\System32\wbem\WmiPrvSE.exe", "WMI Provider Host", "Microsoft Corporation", 0.3, 0.2, 6.3, 18, 4, 0.0, 0, Priority::Normal),
        dp(852, 712, "winlogon.exe", "", "", "Windows Logon Application", "Microsoft Corporation", 0.0, 0.0, 6.7, 14, 0, 0.0, 1, Priority::High),
        dp(2204, 852, "explorer.exe", "File Explorer", r"C:\Windows\explorer.exe", "Windows Explorer", "Microsoft Corporation", 1.4, 0.9, 0.7, 214, 30, 2.6, 1, Priority::Normal),
        dp(3320, 2204, "WindowsTerminal.exe", "Windows PowerShell — rustyfytmg", r"C:\Program Files\WindowsApps\Microsoft.WindowsTerminal\WindowsTerminal.exe", "Windows Terminal", "Microsoft Corporation", 0.8, 0.6, 1.4, 142, 18, 1.2, 1, Priority::Normal),
        dp(4012, 2204, "Code.exe", "app.rs - RustyFytmg - Visual Studio Code", r"C:\Users\you\AppData\Local\Programs\Microsoft VS Code\Code.exe", "Visual Studio Code", "Microsoft Corporation", 4.6, 3.0, 1.9, 812, 120, 4.8, 1, Priority::Normal),
        dp(4128, 4012, "Code.exe", "Extension Host (Process)", r"C:\Users\you\AppData\Local\Programs\Microsoft VS Code\Code.exe", "Visual Studio Code", "Microsoft Corporation", 1.8, 1.2, 2.2, 356, 26, 1.1, 1, Priority::Normal),
        dp(4288, 4012, "Code.exe", "Rust Analyzer", r"C:\Users\you\AppData\Local\Programs\Microsoft VS Code\Code.exe", "Visual Studio Code", "Microsoft Corporation", 6.2, 4.2, 2.6, 1240, 88, 3.4, 1, Priority::BelowNormal),
        dp(5108, 2204, "msedge.exe", "Rust documentation - Microsoft Edge", r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe", "Microsoft Edge", "Microsoft Corporation", 5.8, 4.5, 3.0, 684, 44, 13.5, 1, Priority::Normal),
        dp(5240, 5108, "msedge.exe", "Renderer", r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe", "Microsoft Edge", "Microsoft Corporation", 2.4, 2.0, 3.3, 452, 20, 6.2, 1, Priority::Normal),
        dp(5388, 5108, "msedge.exe", "GPU Process", r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe", "Microsoft Edge", "Microsoft Corporation", 1.2, 0.8, 3.7, 196, 8, 4.0, 1, Priority::Normal),
        dp(6120, 2204, "Spotify.exe", "Spotify Premium", r"C:\Users\you\AppData\Roaming\Spotify\Spotify.exe", "Spotify", "Spotify AB", 2.1, 1.3, 4.1, 328, 16, 1.8, 1, Priority::Normal),
        dp(6480, 2204, "OneDrive.exe", "", r"C:\Users\you\AppData\Local\Microsoft\OneDrive\OneDrive.exe", "Microsoft OneDrive", "Microsoft Corporation", 0.6, 0.5, 4.5, 118, 24, 0.0, 1, Priority::BelowNormal),
        dp(6832, 2204, "Discord.exe", "Rust Developers — Discord", r"C:\Users\you\AppData\Local\Discord\app-1.0.9160\Discord.exe", "Discord", "Discord Inc.", 3.2, 2.4, 4.9, 512, 14, 2.4, 1, Priority::Normal),
        dp(7204, 2204, "steam.exe", "Steam", r"C:\Program Files (x86)\Steam\steam.exe", "Steam Client Bootstrapper", "Valve Corporation", 1.1, 0.9, 5.4, 268, 10, 1.6, 1, Priority::Normal),
        dp(7412, 2204, "rustyfytmg.exe", "RustyFytmg — Task Manager", r"C:\Users\you\AppData\Local\Programs\RustyFytmg\rustyfytmg.exe", "RustyFytmg Task Manager", "RustyFytmg", 2.4, 1.0, 0.2, 168, 12, 2.2, 1, Priority::Normal),
        dp(8210, 760, "SearchIndexer.exe", "", r"C:\Windows\System32\SearchIndexer.exe", "Microsoft Windows Search Indexer", "Microsoft Corporation", 0.9, 0.7, 5.9, 132, 28, 0.0, 0, Priority::BelowNormal),
        dp(9001, 760, "Teams.exe", "", r"C:\Program Files\WindowsApps\MSTeams\Teams.exe", "Microsoft Teams", "Microsoft Corporation", 0.5, 0.3, 6.2, 384, 6, 0.2, 2, Priority::Normal),
        dp(9320, 2204, "Photos.exe", "", r"C:\Program Files\WindowsApps\Microsoft.Windows.Photos\Photos.exe", "Microsoft Photos", "Microsoft Corporation", 0.4, 0.3, 6.6, 86, 4, 0.8, 1, Priority::BelowNormal),
    ]
}

#[derive(Clone)]
struct DemoService {
    name: &'static str,
    display: &'static str,
    description: &'static str,
    state: ServiceState,
    start_type: ServiceStartType,
    pid: u32,
    account: &'static str,
}

fn demo_services() -> Vec<DemoService> {
    use ServiceStartType::*;
    use ServiceState::*;
    vec![
        DemoService { name: "Appinfo", display: "Application Information", description: "Facilitates the running of interactive applications with additional administrative privileges.", state: Running, start_type: Manual, pid: 1188, account: "LocalSystem" },
        DemoService { name: "AudioSrv", display: "Windows Audio", description: "Manages audio for Windows-based programs.", state: Running, start_type: Automatic, pid: 1040, account: "LocalService" },
        DemoService { name: "BFE", display: "Base Filtering Engine", description: "The Base Filtering Engine (BFE) is a service that manages firewall and Internet Protocol security (IPsec) policies.", state: Running, start_type: Automatic, pid: 916, account: "LocalService" },
        DemoService { name: "CryptSvc", display: "Cryptographic Services", description: "Provides cryptographic services such as key management and certificate validation.", state: Running, start_type: Automatic, pid: 916, account: "Network Service" },
        DemoService { name: "Dhcp", display: "DHCP Client", description: "Registers and updates IP addresses and DNS records for this computer.", state: Running, start_type: Automatic, pid: 1040, account: "LocalService" },
        DemoService { name: "Dnscache", display: "DNS Client", description: "Caches DNS names and registers the full computer name.", state: Running, start_type: Automatic, pid: 1040, account: "Network Service" },
        DemoService { name: "Docker", display: "Docker Desktop Service", description: "Starts Docker containers and manages the Docker engine on this computer.", state: Stopped, start_type: Automatic, pid: 0, account: "LocalSystem" },
        DemoService { name: "EventLog", display: "Windows Event Log", description: "Manages events and event logs collected from Windows and applications.", state: Running, start_type: Automatic, pid: 916, account: "LocalService" },
        DemoService { name: "gpsvc", display: "Group Policy Client", description: "Applies Group Policy settings for users and computers.", state: Running, start_type: Automatic, pid: 1188, account: "LocalSystem" },
        DemoService { name: "LanmanWorkstation", display: "Workstation", description: "Creates and maintains connections to remote servers and network shares.", state: Running, start_type: Automatic, pid: 1188, account: "Network Service" },
        DemoService { name: "PlugPlay", display: "Plug and Play", description: "Enables automatic detection and configuration of devices with little or no user input.", state: Running, start_type: Manual, pid: 916, account: "LocalSystem" },
        DemoService { name: "Power", display: "Power", description: "Manages power policy and power notifications.", state: Running, start_type: Automatic, pid: 916, account: "LocalSystem" },
        DemoService { name: "RpcSs", display: "Remote Procedure Call (RPC)", description: "The RPC service manages object activation requests and resolves endpoints.", state: Running, start_type: Automatic, pid: 916, account: "Network Service" },
        DemoService { name: "Schedule", display: "Task Scheduler", description: "Lets you configure and schedule automated tasks on this computer.", state: Running, start_type: Automatic, pid: 1188, account: "LocalSystem" },
        DemoService { name: "Spooler", display: "Print Spooler", description: "Loads files to memory for later printing.", state: Running, start_type: Automatic, pid: 1320, account: "LocalSystem" },
        DemoService { name: "TermService", display: "Remote Desktop Services", description: "Allows users to connect interactively to a remote computer.", state: Running, start_type: Manual, pid: 1188, account: "Network Service" },
        DemoService { name: "Themes", display: "Themes", description: "Provides user experience theme management.", state: Running, start_type: Automatic, pid: 1040, account: "LocalSystem" },
        DemoService { name: "WinDefend", display: "Microsoft Defender Antivirus Service", description: "Helps protect users from malware and other potentially unwanted software.", state: Running, start_type: Automatic, pid: 1488, account: "LocalSystem" },
        DemoService { name: "WlanSvc", display: "WLAN AutoConfig", description: "Configures and manages wireless network connections.", state: Running, start_type: Automatic, pid: 1188, account: "LocalSystem" },
        DemoService { name: "WSearch", display: "Windows Search", description: "Provides content indexing, property caching, and search results for files and other items.", state: Running, start_type: Automatic, pid: 8210, account: "LocalSystem" },
        DemoService { name: "wuauserv", display: "Windows Update", description: "Enables the detection, download, and installation of updates for Windows and other programs.", state: Stopped, start_type: Manual, pid: 0, account: "LocalSystem" },
    ]
}

fn demo_startups() -> Vec<StartupEntry> {
    let items: [(&str, &str, &str, &str, &str, StartupSource, bool, &str, bool); 11] = [
        ("hkcu-run|HKCU|Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run|OneDrive", "OneDrive", r#"\"C:\Users\you\AppData\Local\Microsoft\OneDrive\OneDrive.exe\" /background"#, "Microsoft Corporation", r"C:\Users\you\AppData\Local\Microsoft\OneDrive\OneDrive.exe", StartupSource::RegistryHkcu, true, "Low", false),
        ("hkcu-run|HKCU|Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run|Discord", "Discord", r#"\"C:\Users\you\AppData\Local\Discord\Update.exe\" --processStart Discord.exe"#, "Discord Inc.", r"C:\Users\you\AppData\Local\Discord\Update.exe", StartupSource::RegistryHkcu, true, "Medium", false),
        ("hkcu-run|HKCU|Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run|Steam", "Steam", r#"\"C:\Program Files (x86)\Steam\steam.exe\" -silent"#, "Valve Corporation", r"C:\Program Files (x86)\Steam\steam.exe", StartupSource::RegistryHkcu, true, "Medium", false),
        ("hkcu-run|HKCU|Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run|Spotify", "Spotify", r#"\"C:\Users\you\AppData\Roaming\Spotify\Spotify.exe\" --autostart"#, "Spotify AB", r"C:\Users\you\AppData\Roaming\Spotify\Spotify.exe", StartupSource::RegistryHkcu, false, "None", true),
        ("hklm-run|HKLM|Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run|SecurityHealth", "SecurityHealth", r"%windir%\system32\SecurityHealthSystray.exe", "Microsoft Corporation", r"C:\Windows\system32\SecurityHealthSystray.exe", StartupSource::RegistryHklm, true, "Low", false),
        ("hklm-run|HKLM|Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run|RtkAudUService", "RtkAudUService", r#"\"C:\Windows\System32\DriverStore\FileRepository\realtekservice\RtkAudUService64.exe\" -background"#, "Realtek Semiconductor", r"C:\Windows\System32\DriverStore\FileRepository\realtekservice\RtkAudUService64.exe", StartupSource::RegistryHklm, true, "Medium", false),
        ("hklm-run|HKLM|Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run|Docker Desktop", "Docker Desktop", r#"\"C:\Program Files\Docker\Docker\Docker Desktop.exe\" -Autostart"#, "Docker Inc.", r"C:\Program Files\Docker\Docker\Docker Desktop.exe", StartupSource::RegistryHklm, true, "Medium", false),
        ("hklm-run|HKLM|Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run|MicrosoftEdgeAutoLaunch", "MicrosoftEdgeAutoLaunch", r#"\"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe\" --no-startup-window"#, "Microsoft Corporation", r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe", StartupSource::RegistryHklm, true, "Low", false),
        ("hklm-run32|HKLM|Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run32|TeamsMachineInstaller", "TeamsMachineInstaller", r#"\"C:\Program Files (x86)\Microsoft\Teams\Update.exe\" --processStart \"Teams.exe\" --process-start-args \"--system-initiated\""#, "Microsoft Corporation", r"C:\Program Files (x86)\Microsoft\Teams\Update.exe", StartupSource::RegistryHklmWow64, false, "None", false),
        ("user-folder|HKCU|Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\StartupFolder|Backup Notes.lnk", "Backup Notes", r"C:\Users\you\AppData\Roaming\Microsoft\Windows\Start Menu\Programs\Startup\Backup Notes.lnk", "", r"C:\Users\you\AppData\Roaming\Microsoft\Windows\Start Menu\Programs\Startup\Backup Notes.lnk", StartupSource::StartupFolderUser, true, "Low", false),
        ("common-folder|HKLM|Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\StartupFolder|IT Welcome.lnk", "IT Welcome", r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs\Startup\IT Welcome.lnk", "", r"C:\ProgramData\Microsoft\Windows\Start Menu\Programs\Startup\IT Welcome.lnk", StartupSource::StartupFolderCommon, false, "None", true),
    ];
    items
        .into_iter()
        .map(|(id, name, command, publisher, target, source, enabled, impact, default_disabled)| {
            let location = match source {
                StartupSource::RegistryHkcu => "Registry (current user) — Software\\Microsoft\\Windows\\CurrentVersion\\Run".to_string(),
                StartupSource::RegistryHklm => "Registry (all users) — Software\\Microsoft\\Windows\\CurrentVersion\\Run".to_string(),
                StartupSource::RegistryHklmWow64 => "Registry (32-bit, all users) — Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run".to_string(),
                StartupSource::StartupFolderUser => "Startup folder (current user)".to_string(),
                StartupSource::StartupFolderCommon => "Startup folder (all users)".to_string(),
            };
            StartupEntry {
                id: id.to_string(),
                name: name.to_string(),
                command: command.to_string(),
                location,
                publisher: publisher.to_string(),
                enabled: enabled && !default_disabled,
                impact,
                source,
                target_path: target.to_string(),
            }
        })
        .collect()
}

pub struct DemoBackend {
    start: Instant,
    tick: u64,
    killed: HashSet<u32>,
    priorities: HashMap<u32, Priority>,
    efficiency: HashSet<u32>,
    affinity: HashMap<u32, u64>,
    startup_enabled: HashMap<String, bool>,
    service_overrides: HashMap<String, (ServiceState, ServiceStartType)>,
    history: HashMap<String, AppHistoryEntry>,
    prev_app: HashMap<String, (f64, u64)>,
}

impl DemoBackend {
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
            tick: 0,
            killed: HashSet::new(),
            priorities: HashMap::new(),
            efficiency: HashSet::new(),
            affinity: HashMap::new(),
            startup_enabled: HashMap::new(),
            service_overrides: HashMap::new(),
            history: HashMap::new(),
            prev_app: HashMap::new(),
        }
    }

    fn wave(tick: f32, phase: f32) -> f32 {
        let a = (tick * 0.23 + phase).sin();
        let b = (tick * 0.61 + phase * 1.7).sin() * 0.45;
        (a + b) / 1.3
    }
}

fn proc_from_template(t: &DemoProc, tick: f32) -> ProcessInfo {
    ProcessInfo {
        pid: t.pid,
        parent_pid: t.parent_pid,
        name: t.name.clone(),
        title: t.title.clone(),
        path: t.path.clone(),
        description: t.description.clone(),
        publisher: t.publisher.clone(),
        user: String::new(),
        user_full: String::new(),
        session_id: t.session_id,
        is_app: !t.title.is_empty(),
        hwnd: if !t.title.is_empty() { t.pid as i64 * 1000 + 7 } else { 0 },
        status: ProcessStatus::Running,
        cpu: 0.0,
        memory: t.memory_mb * 1024 * 1024,
        private_bytes: (t.memory_mb * 1024 * 1024 * 76) / 100,
        disk_read_bps: 0,
        disk_write_bps: 0,
        network_bps: 0,
        gpu: t.gpu,
        gpu_memory: (t.gpu * 48.0) as u64 * 1024 * 1024,
        threads: 4 + (t.pid % 19) + if t.title.is_empty() { 0 } else { 8 },
        handles: 80 + (t.pid % 700),
        priority: t.priority,
        start_time_unix: 1_766_000_000 + (t.pid as u64 % 900) * 37,
        cpu_time_secs: 0.0,
        io_read_bytes: 0,
        io_write_bytes: 0,
        affinity_mask: 0xFFFF,
        is_efficiency: false,
        is_elevated: t.pid < 1300,
    }
}

impl Backend for DemoBackend {
    fn sample(&mut self) -> Snapshot {
        let now = Instant::now();
        let tick = self.tick;
        let tickf = tick as f32;
        self.tick += 1;
        let elapsed = now.duration_since(self.start).as_secs_f64();
        let now_ms = crate::format::now_unix_ms();
        let now_secs = (now_ms / 1000) as u64;

        // CPU: 16 logical cores on an 8-core CPU.
        let cores = 16usize;
        let base_total = 21.0 + Self::wave(tickf, 0.2) * 9.0;
        let mut per_core = Vec::with_capacity(cores);
        for i in 0..cores {
            let v = (base_total + Self::wave(tickf, i as f32 * 0.73) * 18.0 + (i == 2 || i == 9) as i32 as f32 * 9.0)
                .clamp(3.0, 98.0);
            per_core.push(v);
        }
        let cpu_total = per_core.iter().sum::<f32>() / cores as f32;

        let memory_total = 32 * GIB;
        let memory_used = (14.6 * GIB as f64 + Self::wave(tickf, 1.3) as f64 * 0.9 * GIB as f64) as u64;
        let memory_avail = memory_total.saturating_sub(memory_used);

        let mut snap = Snapshot {
            seq: 0,
            collected_ms: now_ms,
            uptime_secs: 3 * 86_400 + 7 * 3_600 + 12 * 60 + elapsed as u64,
            hostname: "DESKTOP-RUSTY".to_string(),
            os_name: "Windows 11 Pro 24H2 (build 26100.2314)".to_string(),
            cpu_name: "AMD Ryzen 7 7800X3D 8-Core Processor".to_string(),
            cpu_base_mhz: 4200,
            logical_cpus: cores,
            physical_cores: 8,
            sockets: 1,
            virtualization: Some(true),
            cpu_total,
            per_core,
            memory_total,
            memory_avail,
            memory_used,
            commit_total: (18.4 * GIB as f64 + Self::wave(tickf, 2.2) as f64 * 0.8 * GIB as f64) as u64,
            commit_limit: 40 * GIB,
            cached_bytes: 4 * GIB + (Self::wave(tickf, 3.0) * 0.3 * GIB as f32) as u64,
            paged_pool: 612 * 1024 * 1024,
            nonpaged_pool: 284 * 1024 * 1024,
            page_size: 4096,
            disks: vec![
                DiskPerf { name: "_Total".into(), label: "Total".into(), active_pct: 8.0, read_bps: 0.0, write_bps: 0.0, total_bytes: 0, free_bytes: 0 },
                DiskPerf { name: "0 C: D:".into(), label: "Disk 0 (C:, D:)".into(), active_pct: (8.0 + Self::wave(tickf, 4.0) * 6.0).clamp(0.0, 100.0), read_bps: (34.0 * 1024.0 * 1024.0 * (1.0 + Self::wave(tickf, 4.5) * 0.7)).max(0.0) as f64, write_bps: (12.0 * 1024.0 * 1024.0 * (1.0 + Self::wave(tickf, 5.1) * 0.8)).max(0.0) as f64, total_bytes: 953 * GIB, free_bytes: 412 * GIB },
                DiskPerf { name: "1 E:".into(), label: "Disk 1 (E:)".into(), active_pct: (3.0 + Self::wave(tickf, 5.0) * 3.0).clamp(0.0, 100.0), read_bps: (6.0 * 1024.0 * 1024.0 * (1.0 + Self::wave(tickf, 5.5) * 0.5)).max(0.0) as f64, write_bps: (2.0 * 1024.0 * 1024.0 * (1.0 + Self::wave(tickf, 6.1) * 0.5)).max(0.0) as f64, total_bytes: 1863 * GIB, free_bytes: 1120 * GIB },
            ],
            volumes: vec![
                VolumeInfo { mount: "C:".into(), label: "Local Disk".into(), fs: "NTFS".into(), total_bytes: 953 * GIB, free_bytes: 412 * GIB },
                VolumeInfo { mount: "D:".into(), label: "Projects".into(), fs: "NTFS".into(), total_bytes: 512 * GIB, free_bytes: 220 * GIB },
                VolumeInfo { mount: "E:".into(), label: "Data".into(), fs: "NTFS".into(), total_bytes: 1863 * GIB, free_bytes: 1120 * GIB },
            ],
            gpus: vec![GpuInfo {
                name: "GPU 0".into(),
                utilization: (24.0 + Self::wave(tickf, 6.0) * 16.0).clamp(0.0, 100.0),
                dedicated_used: (2.8 * GIB as f64 + Self::wave(tickf, 6.6) as f64 * 0.35 * GIB as f64) as u64,
                shared_used: 420 * 1024 * 1024,
            }],
            networks: vec![NetworkInfo {
                name: "Wi-Fi".into(),
                description: "Intel(R) Wi-Fi 6E AX210 160MHz".into(),
                received_bps: (1.2 * 1024.0 * 1024.0 * (1.0 + Self::wave(tickf, 7.0) * 0.65)).max(0.0) as f64,
                sent_bps: (180.0 * 1024.0 * (1.0 + Self::wave(tickf, 7.6) * 0.7)).max(0.0) as f64,
                link_speed_bps: 866_000_000,
            }],
            processes: Vec::new(),
            services: Vec::new(),
            startup: Vec::new(),
            users: Vec::new(),
            app_history: Vec::new(),
            current_session_id: 1,
            is_elevated: true,
            notice: None,
            demo: true,
        };

        // Processes.
        let app_map: HashMap<u32, (String, String)> = demo_process_templates()
            .into_iter()
            .map(|t| (t.pid, (t.title.clone(), t.name.clone())))
            .collect();
        let _ = app_map;
        let templates = demo_process_templates();
        let mut alive: HashSet<u32> = HashSet::new();
        let mut procs: Vec<ProcessInfo> = Vec::new();
        for t in &templates {
            if self.killed.contains(&t.pid) {
                continue;
            }
            alive.insert(t.pid);
            let mut p = proc_from_template(t, tickf);
            if t.pid == 0 {
                p.name = "System Idle Process".into();
                p.description = "System Idle Process".into();
                p.cpu = (100.0 - cpu_total).clamp(0.0, 100.0);
                p.cpu_time_secs = elapsed * cores as f64 * 0.76;
                p.affinity_mask = 0xFFFF;
                p.is_elevated = false;
            } else {
                let cpu = (t.base_cpu + t.amp * Self::wave(tickf, t.phase + t.pid as f32 * 0.01)).max(0.0);
                p.cpu = cpu;
                p.cpu_time_secs = (36.0 + elapsed + t.pid as f64 * 0.31) * (cpu as f64 / 100.0) * cores as f64;
                let disk_read = (t.disk_kb as f64 * 1024.0 * (1.0 + Self::wave(tickf, t.phase + 1.7) as f64 * 0.6)).max(0.0);
                let disk_write = (t.disk_kb as f64 * 420.0 * (1.0 + Self::wave(tickf, t.phase + 2.3) as f64 * 0.7)).max(0.0);
                p.disk_read_bps = disk_read as u64;
                p.disk_write_bps = disk_write as u64;
                p.io_read_bytes = ((elapsed + 60.0) * disk_read) as u64;
                p.io_write_bytes = ((elapsed + 60.0) * disk_write) as u64;
                p.network_bps = if t.pid == 5108 {
                    (Self::wave(tickf, 8.0) * 600_000.0 + 1_100_000.0).max(0.0) as u64
                } else if t.pid == 6120 {
                    340_000
                } else {
                    0
                };
                p.gpu = (t.gpu * (1.0 + Self::wave(tickf, t.phase + 0.5) * 0.25)).max(0.0);
                if t.session_id == 1 {
                    p.user = "you".into();
                    p.user_full = "DESKTOP-RUSTY\\you".into();
                } else {
                    p.user = "alex".into();
                    p.user_full = "DESKTOP-RUSTY\\alex".into();
                }
                if let Some(priority) = self.priorities.get(&t.pid) {
                    p.priority = *priority;
                }
                p.is_efficiency = self.efficiency.contains(&t.pid);
                if let Some(mask) = self.affinity.get(&t.pid) {
                    p.affinity_mask = *mask;
                }
            }
            procs.push(p);
        }
        procs.sort_by(|a, b| {
            b.is_app
                .cmp(&a.is_app)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                .then_with(|| a.pid.cmp(&b.pid))
        });

        // App history accumulation.
        for entry in self.history.values_mut() {
            entry.running = false;
            entry.current_pid = None;
        }
        for p in procs.iter().filter(|p| p.is_app) {
            let key = if p.path.is_empty() { format!("name:{}", p.name.to_lowercase()) } else { p.path.to_lowercase() };
            let io_total = p.io_read_bytes.saturating_add(p.io_write_bytes);
            let is_new = !self.history.contains_key(&key);
            let entry = self.history.entry(key.clone()).or_insert_with(|| AppHistoryEntry {
                key: key.clone(),
                name: if p.description.is_empty() { p.name.clone() } else { p.description.clone() },
                publisher: p.publisher.clone(),
                path: p.path.clone(),
                first_seen_unix: now_secs.saturating_sub(3600),
                ..Default::default()
            });
            if let Some(&(prev_cpu, prev_io)) = self.prev_app.get(&key) {
                entry.cpu_time_secs += (p.cpu_time_secs - prev_cpu).max(0.0);
                if !is_new {
                    entry.disk_bytes = entry.disk_bytes.saturating_add(io_total.saturating_sub(prev_io));
                }
            }
            entry.peak_memory = entry.peak_memory.max(p.memory);
            entry.last_seen_unix = now_secs;
            entry.running = true;
            entry.current_pid = Some(p.pid);
            entry.hwnd = p.hwnd;
            self.prev_app.insert(key, (p.cpu_time_secs, io_total));
        }
        let mut history: Vec<AppHistoryEntry> = self.history.values().cloned().collect();
        history.sort_by(|a, b| {
            b.running
                .cmp(&a.running)
                .then_with(|| b.cpu_time_secs.partial_cmp(&a.cpu_time_secs).unwrap_or(std::cmp::Ordering::Equal))
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        snap.app_history = history;

        // Services with per-session overrides.
        snap.services = demo_services()
            .into_iter()
            .map(|s| {
                let (mut state, mut start_type) = (s.state, s.start_type);
                if let Some(&(st, start)) = self.service_overrides.get(s.name) {
                    state = st;
                    start_type = start;
                }
                ServiceInfo {
                    name: s.name.to_string(),
                    display_name: s.display.to_string(),
                    description: s.description.to_string(),
                    state,
                    start_type,
                    pid: if state == ServiceState::Running { s.pid } else { 0 },
                    account: s.account.to_string(),
                    path: format!(r"C:\Windows\System32\{}", s.name.to_lowercase()),
                }
            })
            .collect::<Vec<_>>();
        snap.services.sort_by(|a, b| a.sorted_name().to_lowercase().cmp(&b.sorted_name().to_lowercase()));

        // Startup items with toggle overrides.
        snap.startup = demo_startups()
            .into_iter()
            .map(|mut e| {
                if let Some(&enabled) = self.startup_enabled.get(&e.id) {
                    e.enabled = enabled;
                    e.impact = if !enabled {
                        "None"
                    } else if e.publisher.to_ascii_lowercase().contains("microsoft") {
                        "Low"
                    } else {
                        "Medium"
                    };
                }
                e
            })
            .collect();

        // Users aggregated per session.
        for (session_id, user, domain, state, station) in [
            (1u32, "you", "DESKTOP-RUSTY", SessionState::Active, "Console"),
            (2u32, "alex", "DESKTOP-RUSTY", SessionState::Disconnected, "RDP-Tcp#4"),
        ] {
            let mine: Vec<&ProcessInfo> = procs.iter().filter(|p| p.session_id == session_id).collect();
            snap.users.push(UserSession {
                session_id,
                user: user.to_string(),
                domain: domain.to_string(),
                state,
                name: station.to_string(),
                cpu: mine.iter().map(|p| p.cpu).sum(),
                memory: mine.iter().map(|p| p.memory).sum(),
                disk_bps: mine.iter().map(|p| p.disk_bps()).sum(),
                processes: mine.len() as u32,
            });
        }

        snap.processes = procs;
        snap
    }

    fn apply(&mut self, action: Action) -> (String, bool) {
        match action {
            Action::EndTask { pid, name, .. } | Action::EndProcess { pid, name } => {
                self.killed.insert(pid);
                ("Demo: ended ".to_string() + &name + &format!(" (PID {pid})."), false)
            }
            Action::EndProcessTree { pid, name } => {
                let templates = demo_process_templates();
                let mut to_kill = HashSet::new();
                let mut stack = vec![pid];
                while let Some(cur) = stack.pop() {
                    if to_kill.insert(cur) {
                        for t in templates.iter().filter(|t| t.parent_pid == cur) {
                            stack.push(t.pid);
                        }
                    }
                }
                let count = to_kill.len();
                self.killed.extend(to_kill);
                (format!("Demo: ended process tree for {name} ({count} process(es))."), false)
            }
            Action::SetPriority { pid, priority } => {
                self.priorities.insert(pid, priority);
                (format!("Demo: priority of PID {pid} set to {}.", priority.label()), false)
            }
            Action::SetAffinity { pid, mask } => {
                self.affinity.insert(pid, mask);
                (format!("Demo: affinity of PID {pid} updated."), false)
            }
            Action::SetEfficiency { pid, enabled } => {
                if enabled {
                    self.efficiency.insert(pid);
                } else {
                    self.efficiency.remove(&pid);
                }
                (format!("Demo: Efficiency mode {} for PID {pid}.", if enabled { "enabled" } else { "disabled" }), false)
            }
            Action::CreateDump { pid, name } => (
                format!("Demo: a dump for {name} (PID {pid}) would be saved to the Temp folder."),
                false,
            ),
            Action::SwitchTo { .. } => ("Demo: would switch to the application window.".to_string(), false),
            Action::OpenLocation { label, .. } => (format!("Demo: would open the file location for {label}."), false),
            Action::RunNewTask { command, admin } => (
                format!("Demo: would start '{}' {}.", command, if admin { "as administrator" } else { "as the current user" }),
                false,
            ),
            Action::ToggleStartup { id, enable } => {
                self.startup_enabled.insert(id, enable);
                ("Demo: startup item updated.".to_string(), false)
            }
            Action::ServiceAction { name, action } => {
                let current = demo_services().into_iter().find(|s| s.name == name);
                let Some(s) = current else {
                    return (format!("Demo: service '{name}' not found."), true);
                };
                let (old_state, old_start) = self.service_overrides.get(&name).copied().unwrap_or((s.state, s.start_type));
                let new_state = match action {
                    ServiceAction::Start | ServiceAction::Restart => ServiceState::Running,
                    ServiceAction::Stop => ServiceState::Stopped,
                    ServiceAction::Pause => ServiceState::Paused,
                    ServiceAction::Resume => ServiceState::Running,
                };
                self.service_overrides.insert(name.clone(), (new_state, old_start));
                let _ = old_state;
                (format!("Demo: service '{name}' {} ({}).", action.verb(), new_state.label().to_lowercase()), false)
            }
            Action::SetServiceStartType { name, start_type } => {
                let current = demo_services().into_iter().find(|s| s.name == name);
                let Some(s) = current else {
                    return (format!("Demo: service '{name}' not found."), true);
                };
                let (old_state, _) = self.service_overrides.get(&name).copied().unwrap_or((s.state, s.start_type));
                self.service_overrides.insert(name.clone(), (old_state, start_type));
                (format!("Demo: startup type of '{name}' set to {}.", start_type.label()), false)
            }
            Action::SignOffSession { user, .. } => (format!("Demo: would sign off {user}."), false),
            Action::DisconnectSession { user, .. } => (format!("Demo: would disconnect {user}."), false),
            Action::OpenServicesConsole => ("Demo: would open services.msc.".to_string(), false),
            Action::ClearAppHistory => {
                self.history.clear();
                self.prev_app.clear();
                ("Demo: app history cleared.".to_string(), false)
            }
        }
    }
}
