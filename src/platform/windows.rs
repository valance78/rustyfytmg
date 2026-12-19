//! Native Windows backend built on Win32, PDH and WTS APIs.
//!
//! Everything here runs on the sampler thread. Handles are wrapped so they are
//! always closed, and blocking service waits happen off the UI thread.

#![allow(clippy::too_many_arguments)]
#![allow(clippy::missing_safety_doc)]

use crate::model::*;
use crate::platform::Backend;
use std::collections::{BTreeMap, HashMap};
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::ptr::{null, null_mut};
use std::slice;
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::core::PWSTR;
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, BOOL, ERROR_MORE_DATA, ERROR_SUCCESS, FILETIME, HANDLE, HWND,
    INVALID_HANDLE_VALUE, LPARAM, NO_ERROR, WAIT_OBJECT_0,
};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    FreeMibTable, GetIfTable2, MIB_IF_TABLE2, IF_TYPE_SOFTWARE_LOOPBACK,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, LookupAccountSidW, TokenElevation, TokenUser, SID_NAME_USE,
    TOKEN_ELEVATION, TOKEN_QUERY, TOKEN_USER,
};
use windows_sys::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetFileVersionInfoSizeW, GetFileVersionInfoW,
    VerQueryValueW,
};
use windows_sys::Win32::System::Diagnostics::Debug::{
    MiniDumpWriteDump, MiniDumpWithFullMemory, MINIDUMP_TYPE,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhOpenQueryW, PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA, PDH_FMT_COUNTERVALUE_ITEM_W,
    PDH_FMT_DOUBLE, PDH_MORE_DATA,
};
use windows_sys::Win32::System::ProcessStatus::{
    GetPerformanceInfo, K32GetProcessMemoryInfo, PERFORMANCE_INFORMATION,
    PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegEnumValueW, RegGetValueW, RegOpenKeyExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE, REG_BINARY, REG_EXPAND_SZ,
    REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_DWORD, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ,
};
use windows_sys::Win32::System::RemoteDesktop::{
    ProcessIdToSessionId, WTSDisconnectSession, WTSEnumerateSessionsW, WTSFreeMemory,
    WTSLogoffSession, WTSQuerySessionInformationW, WTS_CURRENT_SERVER_HANDLE, WTS_SESSION_INFOW,
    WTSUserName, WTSDomainName,
};
use windows_sys::Win32::System::Services::{
    ChangeServiceConfigW, CloseServiceHandle, ControlService, EnumServicesStatusExW, OpenSCManagerW,
    OpenServiceW, QueryServiceConfig2W, QueryServiceConfigW, QueryServiceStatusEx,
    StartServiceW, ENUM_SERVICE_STATUS_PROCESSW, QUERY_SERVICE_CONFIGW, SC_ENUM_PROCESS_INFO,
    SC_HANDLE, SC_MANAGER_CONNECT, SC_MANAGER_ENUMERATE_SERVICE, SC_STATUS_PROCESS_INFO,
    SERVICE_CHANGE_CONFIG, SERVICE_CONFIG_DESCRIPTION, SERVICE_CONTROL_CONTINUE,
    SERVICE_CONTROL_PAUSE, SERVICE_CONTROL_STOP, SERVICE_NO_CHANGE, SERVICE_PAUSE_CONTINUE,
    SERVICE_QUERY_CONFIG, SERVICE_QUERY_STATUS, SERVICE_START, SERVICE_STATE_ALL, SERVICE_STOP,
    SERVICE_WIN32, SERVICE_DESCRIPTIONW, SERVICE_STATUS, SERVICE_STATUS_PROCESS,
};
use windows_sys::Win32::System::SystemInformation::{
    GetLogicalProcessorInformationEx, GetSystemInfo, GetTickCount64, GlobalMemoryStatusEx,
    RelationProcessorCore, RelationProcessorPackage, MEMORYSTATUSEX,
    SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX, SYSTEM_INFO,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, GetPriorityClass, GetProcessAffinityMask,
    GetProcessHandleCount, GetProcessInformation, GetProcessIoCounters, GetProcessTimes,
    IsProcessorFeaturePresent, OpenProcess, OpenProcessToken, QueryFullProcessImageNameW,
    SetPriorityClass, SetProcessAffinityMask, SetProcessInformation, TerminateProcess,
    WaitForSingleObject, ABOVE_NORMAL_PRIORITY_CLASS, BELOW_NORMAL_PRIORITY_CLASS,
    HIGH_PRIORITY_CLASS, IDLE_PRIORITY_CLASS, IO_COUNTERS, NORMAL_PRIORITY_CLASS,
    PF_VIRT_FIRMWARE_ENABLED, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
    PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
    PROCESS_QUERY_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION,
    PROCESS_TERMINATE, PROCESS_VM_READ, ProcessPowerThrottling, REALTIME_PRIORITY_CLASS,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowLongW, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IsHungAppWindow, IsIconic, IsWindow, IsWindowVisible, PostMessageW,
    SetForegroundWindow, ShowWindow, GWL_EXSTYLE, SW_RESTORE, SW_SHOW, SW_SHOWNORMAL, WM_CLOSE,
    WS_EX_TOOLWINDOW,
};

// ---------------------------------------------------------------------------
// Small RAII and FFI helpers
// ---------------------------------------------------------------------------

struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

struct OwnedScHandle(SC_HANDLE);

impl Drop for OwnedScHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                CloseServiceHandle(self.0);
            }
        }
    }
}

struct OwnedHkey(HKEY);

impl Drop for OwnedHkey {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                RegCloseKey(self.0);
            }
        }
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn from_wide_buf(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

unsafe fn pwstr_to_string(ptr: PWSTR) -> String {
    if ptr.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while *ptr.add(len) != 0 {
        len += 1;
        if len >= 32_768 {
            break;
        }
    }
    String::from_utf16_lossy(slice::from_raw_parts(ptr, len))
}

fn win_err(code: u32) -> String {
    if code == 0 {
        return "unknown Windows error".to_string();
    }
    std::io::Error::from_raw_os_error(code as i32).to_string()
}

fn last_err(prefix: &str) -> String {
    let code = unsafe { GetLastError() };
    format!("{prefix}: {}", win_err(code))
}

fn filetime_to_u64(ft: &FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | ft.dwLowDateTime as u64
}

fn expand_env(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        if let Some(end) = after.find('%') {
            let name = &after[..end];
            if name.is_empty() {
                out.push('%');
            } else if let Ok(val) = std::env::var(name) {
                out.push_str(&val);
            } else {
                out.push('%');
                out.push_str(name);
                out.push('%');
            }
            rest = &after[end + 1..];
        } else {
            out.push('%');
            rest = after;
            break;
        }
    }
    out.push_str(rest);
    out
}

fn shell_execute(verb: &str, file: &str, params: Option<&str>, show: i32) -> Result<(), String> {
    let verb_w = to_wide(verb);
    let file_w = to_wide(file);
    let params_w = params.map(to_wide);
    let result = unsafe {
        ShellExecuteW(
            null_mut(),
            verb_w.as_ptr(),
            file_w.as_ptr(),
            params_w.as_ref().map(|p| p.as_ptr()).unwrap_or(null()),
            null(),
            show,
        )
    };
    let code = result as isize;
    if code > 32 {
        Ok(())
    } else {
        Err(format!(
            "ShellExecute failed for '{}' (code {}).",
            file, code
        ))
    }
}

// ---------------------------------------------------------------------------
// Static system information
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct SystemStatic {
    hostname: String,
    os_name: String,
    cpu_name: String,
    cpu_base_mhz: u32,
    logical_cpus: usize,
    physical_cores: usize,
    sockets: usize,
    virtualization: Option<bool>,
    is_elevated: bool,
    page_size: u64,
}

fn reg_string(root: HKEY, subkey: &str, value: &str) -> Option<String> {
    let subkey_w = to_wide(subkey);
    let value_w = to_wide(value);
    let mut ty: u32 = 0;
    let mut size: u32 = 0;
    let flags = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ;
    let rc = unsafe {
        RegGetValueW(
            root,
            subkey_w.as_ptr(),
            value_w.as_ptr(),
            flags,
            &mut ty,
            null_mut(),
            &mut size,
        )
    };
    if rc != ERROR_SUCCESS || size == 0 {
        return None;
    }
    let mut buf = vec![0u16; (size as usize) / 2 + 2];
    let mut size2 = (buf.len() * 2) as u32;
    let rc = unsafe {
        RegGetValueW(
            root,
            subkey_w.as_ptr(),
            value_w.as_ptr(),
            flags,
            &mut ty,
            buf.as_mut_ptr() as *mut c_void,
            &mut size2,
        )
    };
    if rc != ERROR_SUCCESS {
        return None;
    }
    let text = from_wide_buf(&buf);
    let text = if text.is_empty() { None } else { Some(text) };
    text
}

fn reg_dword(root: HKEY, subkey: &str, value: &str) -> Option<u32> {
    let subkey_w = to_wide(subkey);
    let value_w = to_wide(value);
    let mut data: u32 = 0;
    let mut size: u32 = size_of::<u32>() as u32;
    let rc = unsafe {
        RegGetValueW(
            root,
            subkey_w.as_ptr(),
            value_w.as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            &mut data as *mut u32 as *mut c_void,
            &mut size,
        )
    };
    if rc == ERROR_SUCCESS {
        Some(data)
    } else {
        None
    }
}

fn current_process_elevated() -> bool {
    unsafe {
        let mut token: HANDLE = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let _token = OwnedHandle(token);
        let mut elevation: TOKEN_ELEVATION = zeroed();
        let mut ret = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut elevation as *mut _ as *mut c_void,
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret,
        );
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

fn count_processor_relation(relation: i32) -> usize {
    unsafe {
        let mut len = 0u32;
        GetLogicalProcessorInformationEx(relation, null_mut(), &mut len);
        if len == 0 {
            return 0;
        }
        let mut buf = vec![0u64; (len as usize) / 8 + 2];
        if GetLogicalProcessorInformationEx(
            relation,
            buf.as_mut_ptr() as *mut SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX,
            &mut len,
        ) == 0
        {
            return 0;
        }
        let base = buf.as_ptr() as *const u8;
        let mut offset = 0usize;
        let mut count = 0usize;
        while offset + size_of::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX>() <= len as usize {
            let entry = &*(base.add(offset) as *const SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX);
            let size = entry.Size as usize;
            if size == 0 {
                break;
            }
            count += 1;
            offset += size;
        }
        count
    }
}

fn collect_system_static() -> SystemStatic {
    let hostname = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "localhost".to_string());
    let product = reg_string(
        HKEY_LOCAL_MACHINE,
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        "ProductName",
    )
    .unwrap_or_else(|| "Windows".to_string());
    let build = reg_string(
        HKEY_LOCAL_MACHINE,
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        "CurrentBuildNumber",
    )
    .and_then(|s| s.parse::<u32>().ok())
    .unwrap_or(0);
    let display_version = reg_string(
        HKEY_LOCAL_MACHINE,
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        "DisplayVersion",
    )
    .unwrap_or_default();
    let ubr = reg_dword(
        HKEY_LOCAL_MACHINE,
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        "UBR",
    )
    .unwrap_or(0);
    let mut os_name = if build >= 22000 && product.contains("Windows 10") {
        product.replace("Windows 10", "Windows 11")
    } else {
        product
    };
    if !display_version.is_empty() {
        os_name.push_str(&format!(" {display_version}"));
    }
    if build > 0 {
        os_name.push_str(&format!(" (build {build}.{ubr})"));
    }

    let cpu_name = reg_string(
        HKEY_LOCAL_MACHINE,
        r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
        "ProcessorNameString",
    )
    .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
    .unwrap_or_else(|| "CPU".to_string());
    let cpu_base_mhz = reg_dword(
        HKEY_LOCAL_MACHINE,
        r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
        "~MHz",
    )
    .unwrap_or(0);

    let mut sysinfo: SYSTEM_INFO = unsafe { zeroed() };
    unsafe {
        GetSystemInfo(&mut sysinfo);
    }
    let logical_cpus = sysinfo.dwNumberOfProcessors as usize;
    let page_size = sysinfo.dwPageSize as u64;
    let physical_cores = count_processor_relation(RelationProcessorCore).max(1);
    let sockets = count_processor_relation(RelationProcessorPackage).max(1);
    let virtualization = Some(unsafe { IsProcessorFeaturePresent(PF_VIRT_FIRMWARE_ENABLED) != 0 });

    SystemStatic {
        hostname,
        os_name,
        cpu_name,
        cpu_base_mhz,
        logical_cpus,
        physical_cores,
        sockets,
        virtualization,
        is_elevated: current_process_elevated(),
        page_size,
    }
}

// ---------------------------------------------------------------------------
// PDH performance counters: CPU, physical disks, GPU
// ---------------------------------------------------------------------------

#[derive(Default)]
struct PdhData {
    cpu_total: f32,
    per_core: Vec<f32>,
    disks: Vec<DiskPerf>,
    gpus: Vec<GpuInfo>,
    gpu_proc: HashMap<u32, (f32, u64)>,
}

struct PdhCollector {
    cpu: Option<(isize, isize)>,
    disk: Option<(isize, isize, isize, isize)>,
    gpu: Option<(isize, isize, isize, isize)>,
}

impl Drop for PdhCollector {
    fn drop(&mut self) {
        unsafe {
            if let Some((q, _)) = self.cpu {
                PdhCloseQuery(q);
            }
            if let Some((q, _, _, _)) = self.disk {
                PdhCloseQuery(q);
            }
            if let Some((q, _, _, _)) = self.gpu {
                PdhCloseQuery(q);
            }
        }
    }
}

fn open_query(paths: &[&str]) -> Option<(isize, Vec<isize>)> {
    unsafe {
        let mut query: isize = 0;
        if PdhOpenQueryW(null(), 0, &mut query) != 0 {
            return None;
        }
        let mut counters = Vec::with_capacity(paths.len());
        for path in paths {
            let path_w = to_wide(path);
            let mut counter: isize = 0;
            let status = PdhAddEnglishCounterW(query, path_w.as_ptr(), 0, &mut counter);
            if status != 0 {
                PdhCloseQuery(query);
                return None;
            }
            counters.push(counter);
        }
        Some((query, counters))
    }
}

fn pdh_array(counter: isize) -> Vec<(String, f64)> {
    unsafe {
        let mut size: u32 = 0;
        let mut count: u32 = 0;
        let status = PdhGetFormattedCounterArrayW(
            counter,
            PDH_FMT_DOUBLE,
            &mut size,
            &mut count,
            null_mut(),
        );
        if status != PDH_MORE_DATA || size == 0 {
            return Vec::new();
        }
        let mut buf = vec![0u64; (size as usize).div_ceil(8) + 2];
        let mut size2 = (buf.len() * 8) as u32;
        let mut count2 = 0u32;
        let status = PdhGetFormattedCounterArrayW(
            counter,
            PDH_FMT_DOUBLE,
            &mut size2,
            &mut count2,
            buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W,
        );
        if status != 0 {
            return Vec::new();
        }
        let items = slice::from_raw_parts(
            buf.as_ptr() as *const PDH_FMT_COUNTERVALUE_ITEM_W,
            count2 as usize,
        );
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            let status = item.FmtValue.CStatus;
            if status != PDH_CSTATUS_VALID_DATA && status != PDH_CSTATUS_NEW_DATA {
                continue;
            }
            let name = pwstr_to_string(item.szName);
            let value = item.FmtValue.Anonymous.doubleValue;
            if value.is_finite() {
                out.push((name, value));
            }
        }
        out
    }
}

fn disk_label(instance: &str) -> String {
    if instance == "_Total" {
        return "Total".to_string();
    }
    let mut parts = instance.split_whitespace();
    let index = parts.next().unwrap_or(instance);
    let drives: Vec<&str> = parts.filter(|p| p.ends_with(':')).collect();
    if drives.is_empty() {
        format!("Disk {index}")
    } else {
        format!("Disk {index} ({})", drives.join(", "))
    }
}

fn drive_space(letter: &str) -> Option<(u64, u64)> {
    let root = to_wide(&format!("{letter}:\\"));
    let mut free_avail: u64 = 0;
    let mut total: u64 = 0;
    let mut free: u64 = 0;
    let ok = unsafe { GetDiskFreeSpaceExW(root.as_ptr(), &mut free_avail, &mut total, &mut free) };
    if ok != 0 && total > 0 {
        Some((total, free))
    } else {
        None
    }
}

fn pid_from_gpu_instance(name: &str) -> Option<u32> {
    let rest = name.strip_prefix("pid_")?;
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse::<u32>().ok()
}

fn gpu_engine_key(name: &str) -> String {
    if let Some(idx) = name.find("_luid_") {
        name[idx..].to_string()
    } else {
        name.to_string()
    }
}

impl PdhCollector {
    fn new() -> Self {
        let cpu = open_query(&[r"\Processor(*)\% Processor Time"]).and_then(|(q, c)| {
            c.first().map(|&first| (q, first))
        });
        let disk = open_query(&[
            r"\PhysicalDisk(*)\% Idle Time",
            r"\PhysicalDisk(*)\Disk Read Bytes/sec",
            r"\PhysicalDisk(*)\Disk Write Bytes/sec",
        ])
        .and_then(|(q, c)| {
            if c.len() == 3 {
                Some((q, c[0], c[1], c[2]))
            } else {
                None
            }
        });
        let gpu = open_query(&[
            r"\GPU Engine(*)\Utilization Percentage",
            r"\GPU Process Memory(*)\Dedicated Usage",
            r"\GPU Process Memory(*)\Shared Usage",
        ])
        .and_then(|(q, c)| {
            if c.len() == 3 {
                Some((q, c[0], c[1], c[2]))
            } else {
                None
            }
        });
        Self { cpu, disk, gpu }
    }

    fn collect(&mut self) -> PdhData {
        let mut data = PdhData::default();

        if let Some((q, counter)) = self.cpu {
            unsafe {
                PdhCollectQueryData(q);
            }
            let mut cores: Vec<(u32, f32)> = Vec::new();
            let mut total = 0.0f32;
            for (name, value) in pdh_array(counter) {
                let v = (value as f32).clamp(0.0, 100.0);
                if name == "_Total" {
                    total = v;
                } else if let Ok(idx) = name.parse::<u32>() {
                    cores.push((idx, v));
                }
            }
            cores.sort_by_key(|(idx, _)| *idx);
            if total == 0.0 && !cores.is_empty() {
                total = cores.iter().map(|(_, v)| *v).sum::<f32>() / cores.len() as f32;
            }
            data.cpu_total = total;
            data.per_core = cores.into_iter().map(|(_, v)| v).collect();
        }

        if let Some((q, idle_counter, read_counter, write_counter)) = self.disk {
            unsafe {
                PdhCollectQueryData(q);
            }
            let mut disks: BTreeMap<String, DiskPerf> = BTreeMap::new();
            for (instance, idle) in pdh_array(idle_counter) {
                let label = disk_label(&instance);
                let mut disk = DiskPerf {
                    name: instance.clone(),
                    label,
                    active_pct: (100.0 - idle as f32).clamp(0.0, 100.0),
                    ..Default::default()
                };
                if instance != "_Total" {
                    let mut parts = instance.split_whitespace();
                    let _index = parts.next();
                    for drive in parts.filter(|p| p.ends_with(':')) {
                        if let Some((total, free)) = drive_space(drive) {
                            disk.total_bytes = disk.total_bytes.saturating_add(total);
                            disk.free_bytes = disk.free_bytes.saturating_add(free);
                        }
                    }
                }
                disks.insert(instance, disk);
            }
            for (instance, read) in pdh_array(read_counter) {
                if let Some(d) = disks.get_mut(&instance) {
                    d.read_bps = read.max(0.0);
                }
            }
            for (instance, write) in pdh_array(write_counter) {
                if let Some(d) = disks.get_mut(&instance) {
                    d.write_bps = write.max(0.0);
                }
            }
            data.disks = disks.into_values().collect();
        }

        if let Some((q, util_counter, dedicated_counter, shared_counter)) = self.gpu {
            unsafe {
                PdhCollectQueryData(q);
            }
            let mut proc_util: HashMap<u32, f32> = HashMap::new();
            let mut engine_totals: HashMap<String, f32> = HashMap::new();
            for (instance, value) in pdh_array(util_counter) {
                if let Some(pid) = pid_from_gpu_instance(&instance) {
                    let v = (value as f32).max(0.0);
                    *proc_util.entry(pid).or_insert(0.0) += v;
                    *engine_totals.entry(gpu_engine_key(&instance)).or_insert(0.0) += v;
                }
            }
            let mut proc_mem: HashMap<u32, u64> = HashMap::new();
            let mut total_dedicated = 0u64;
            let mut total_shared = 0u64;
            for (instance, value) in pdh_array(dedicated_counter) {
                if let Some(pid) = pid_from_gpu_instance(&instance) {
                    let v = value.max(0.0) as u64;
                    *proc_mem.entry(pid).or_insert(0) += v;
                    total_dedicated = total_dedicated.saturating_add(v);
                }
            }
            for (instance, value) in pdh_array(shared_counter) {
                if let Some(pid) = pid_from_gpu_instance(&instance) {
                    let v = value.max(0.0) as u64;
                    *proc_mem.entry(pid).or_insert(0) += v;
                    total_shared = total_shared.saturating_add(v);
                }
            }
            let overall = engine_totals
                .values()
                .copied()
                .fold(0.0_f32, f32::max)
                .clamp(0.0, 100.0);
            if !engine_totals.is_empty() || total_dedicated > 0 || total_shared > 0 {
                data.gpus.push(GpuInfo {
                    name: "GPU 0".to_string(),
                    utilization: overall,
                    dedicated_used: total_dedicated,
                    shared_used: total_shared,
                });
            }
            for (pid, util) in proc_util {
                let entry = data.gpu_proc.entry(pid).or_insert((0.0, 0));
                entry.0 = util.clamp(0.0, 100.0);
            }
            for (pid, mem) in proc_mem {
                let entry = data.gpu_proc.entry(pid).or_insert((0.0, 0));
                entry.1 = mem;
            }
        }

        data
    }
}

// ---------------------------------------------------------------------------
// File version metadata (description / publisher)
// ---------------------------------------------------------------------------

fn version_string(block: &[u8], lang: u16, codepage: u16, key: &str) -> Option<String> {
    let sub = format!("\\StringFileInfo\\{lang:04x}{codepage:04x}\\{key}");
    let sub_w = to_wide(&sub);
    let mut ptr: *mut c_void = null_mut();
    let mut len: u32 = 0;
    let ok = unsafe {
        VerQueryValueW(
            block.as_ptr() as *const c_void,
            sub_w.as_ptr(),
            &mut ptr,
            &mut len,
        )
    };
    if ok == 0 || ptr.is_null() || len == 0 {
        return None;
    }
    let wide = unsafe { slice::from_raw_parts(ptr as *const u16, len as usize) };
    let end = wide.iter().position(|&c| c == 0).unwrap_or(wide.len());
    let s = String::from_utf16_lossy(&wide[..end]).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

fn file_meta(path: &str) -> (String, String) {
    if path.is_empty() {
        return (String::new(), String::new());
    }
    let path_w = to_wide(path);
    unsafe {
        let mut handle: u32 = 0;
        let size = GetFileVersionInfoSizeW(path_w.as_ptr(), &mut handle);
        if size == 0 {
            return (String::new(), String::new());
        }
        let mut block = vec![0u8; size as usize + 4];
        if GetFileVersionInfoW(path_w.as_ptr(), 0, size, block.as_mut_ptr() as *mut c_void) == 0 {
            return (String::new(), String::new());
        }
        let mut lang = 0x0409u16;
        let mut codepage = 0x04b0u16;
        let translation_w = to_wide("\\VarFileInfo\\Translation");
        let mut ptr: *mut c_void = null_mut();
        let mut len: u32 = 0;
        if VerQueryValueW(
            block.as_ptr() as *const c_void,
            translation_w.as_ptr(),
            &mut ptr,
            &mut len,
        ) != 0
            && !ptr.is_null()
            && len >= 4
        {
            let vals = slice::from_raw_parts(ptr as *const u16, 2);
            lang = vals[0];
            codepage = vals[1];
        }
        let mut description = version_string(&block, lang, codepage, "FileDescription")
            .or_else(|| version_string(&block, 0x0409, 0x04b0, "FileDescription"))
            .unwrap_or_default();
        if description.is_empty() {
            description = version_string(&block, lang, codepage, "ProductName")
                .or_else(|| version_string(&block, 0x0409, 0x04b0, "ProductName"))
                .unwrap_or_default();
        }
        let publisher = version_string(&block, lang, codepage, "CompanyName")
            .or_else(|| version_string(&block, 0x0409, 0x04b0, "CompanyName"))
            .unwrap_or_default();
        (description, publisher)
    }
}

struct FileMeta {
    description: String,
    publisher: String,
}

fn cached_file_meta<'a>(cache: &'a mut HashMap<String, FileMeta>, path: &str) -> (String, String) {
    if path.is_empty() {
        return (String::new(), String::new());
    }
    if let Some(meta) = cache.get(path) {
        return (meta.description.clone(), meta.publisher.clone());
    }
    let (description, publisher) = file_meta(path);
    cache.insert(
        path.to_string(),
        FileMeta {
            description: description.clone(),
            publisher: publisher.clone(),
        },
    );
    (description, publisher)
}

// ---------------------------------------------------------------------------
// Windows and processes
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct WindowInfo {
    hwnd: i64,
    title: String,
    not_responding: bool,
}

const IGNORED_WINDOW_CLASSES: [&str; 12] = [
    "Progman",
    "WorkerW",
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "Windows.UI.Core.CoreWindow",
    "MultitaskingViewFrame",
    "XamlExplorerHostIslandWindow",
    "ForegroundStaging",
    "EdgeUiInputTopWndClass",
    "NativeHWNDHost",
    "ApplicationManager_DesktopShellWindow",
    "TaskListThumbnailWnd",
];

unsafe extern "system" fn enum_window_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let map = &mut *(lparam as *mut HashMap<u32, WindowInfo>);
    if IsWindowVisible(hwnd) == 0 {
        return 1;
    }
    let mut pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pid == 0 {
        return 1;
    }
    let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if ex_style & WS_EX_TOOLWINDOW != 0 {
        return 1;
    }
    let mut class_buf = [0u16; 128];
    let class_len = GetClassNameW(hwnd, class_buf.as_mut_ptr(), class_buf.len() as i32);
    if class_len > 0 {
        let class = from_wide_buf(&class_buf[..class_len as usize]);
        if IGNORED_WINDOW_CLASSES.contains(&class.as_str()) {
            return 1;
        }
    }
    let len = GetWindowTextLengthW(hwnd);
    if len <= 0 {
        return 1;
    }
    let mut title_buf = vec![0u16; len as usize + 2];
    let copied = GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as i32);
    if copied <= 0 {
        return 1;
    }
    let title = String::from_utf16_lossy(&title_buf[..copied as usize]);
    if title.trim().is_empty() {
        return 1;
    }
    map.entry(pid).or_insert_with(|| WindowInfo {
        hwnd: hwnd as i64,
        title,
        not_responding: IsHungAppWindow(hwnd) != 0,
    });
    1
}

fn collect_windows() -> HashMap<u32, WindowInfo> {
    let mut map: HashMap<u32, WindowInfo> = HashMap::new();
    unsafe {
        EnumWindows(
            Some(enum_window_proc),
            &mut map as *mut HashMap<u32, WindowInfo> as LPARAM,
        );
    }
    map
}

struct RawProc {
    pid: u32,
    parent_pid: u32,
    threads: u32,
    name: String,
}

fn snapshot_processes() -> Vec<RawProc> {
    let mut out = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE || snap.is_null() {
            return out;
        }
        let _snap = OwnedHandle(snap);
        let mut entry: PROCESSENTRY32W = zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut entry) == 0 {
            return out;
        }
        loop {
            out.push(RawProc {
                pid: entry.th32ProcessID,
                parent_pid: entry.th32ParentProcessID,
                threads: entry.cntThreads,
                name: from_wide_buf(&entry.szExeFile),
            });
            if Process32NextW(snap, &mut entry) == 0 {
                break;
            }
        }
    }
    out
}

fn query_image_path(handle: HANDLE) -> String {
    let mut buf = vec![0u16; 32_768];
    let mut size = buf.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut size) };
    if ok == 0 {
        return String::new();
    }
    from_wide_buf(&buf[..(size as usize).min(buf.len())])
}

fn priority_from_class(class: u32) -> Priority {
    match class {
        IDLE_PRIORITY_CLASS => Priority::Idle,
        BELOW_NORMAL_PRIORITY_CLASS => Priority::BelowNormal,
        NORMAL_PRIORITY_CLASS => Priority::Normal,
        ABOVE_NORMAL_PRIORITY_CLASS => Priority::AboveNormal,
        HIGH_PRIORITY_CLASS => Priority::High,
        REALTIME_PRIORITY_CLASS => Priority::Realtime,
        _ => Priority::Unknown,
    }
}

fn priority_to_class(priority: Priority) -> Option<u32> {
    match priority {
        Priority::Idle => Some(IDLE_PRIORITY_CLASS),
        Priority::BelowNormal => Some(BELOW_NORMAL_PRIORITY_CLASS),
        Priority::Normal => Some(NORMAL_PRIORITY_CLASS),
        Priority::AboveNormal => Some(ABOVE_NORMAL_PRIORITY_CLASS),
        Priority::High => Some(HIGH_PRIORITY_CLASS),
        Priority::Realtime => Some(REALTIME_PRIORITY_CLASS),
        Priority::Unknown => None,
    }
}

fn memory_counters(handle: HANDLE) -> (u64, u64) {
    let mut mem: PROCESS_MEMORY_COUNTERS_EX = unsafe { zeroed() };
    mem.cb = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    let ok = unsafe {
        K32GetProcessMemoryInfo(
            handle,
            &mut mem as *mut PROCESS_MEMORY_COUNTERS_EX as *mut PROCESS_MEMORY_COUNTERS,
            size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        )
    };
    if ok != 0 {
        (mem.WorkingSetSize as u64, mem.PrivateUsage as u64)
    } else {
        (0, 0)
    }
}

#[derive(Clone)]
struct UserCache {
    start_time: u64,
    user: String,
    full: String,
    elevated: bool,
}

fn query_process_user(handle: HANDLE, pid: u32, start_time: u64) -> UserCache {
    let mut result = UserCache {
        start_time,
        user: String::new(),
        full: String::new(),
        elevated: false,
    };
    unsafe {
        let mut token: HANDLE = null_mut();
        if OpenProcessToken(handle, TOKEN_QUERY, &mut token) == 0 || token.is_null() {
            return result;
        }
        let _token = OwnedHandle(token);

        let mut elevation: TOKEN_ELEVATION = zeroed();
        let mut ret = 0u32;
        if GetTokenInformation(
            token,
            TokenElevation,
            &mut elevation as *mut _ as *mut c_void,
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret,
        ) != 0
        {
            result.elevated = elevation.TokenIsElevated != 0;
        }

        let mut needed = 0u32;
        GetTokenInformation(token, TokenUser, null_mut(), 0, &mut needed);
        if needed == 0 {
            return result;
        }
        let mut buf = vec![0u64; (needed as usize).div_ceil(8) + 1];
        if GetTokenInformation(
            token,
            TokenUser,
            buf.as_mut_ptr() as *mut c_void,
            (buf.len() * 8) as u32,
            &mut needed,
        ) == 0
        {
            return result;
        }
        let token_user = &*(buf.as_ptr() as *const TOKEN_USER);
        let sid = token_user.User.Sid;
        if sid.is_null() {
            return result;
        }
        let mut name_buf = vec![0u16; 256];
        let mut domain_buf = vec![0u16; 256];
        let mut name_len = name_buf.len() as u32;
        let mut domain_len = domain_buf.len() as u32;
        let mut sid_type: SID_NAME_USE = 0;
        let ok = LookupAccountSidW(
            null(),
            sid,
            name_buf.as_mut_ptr(),
            &mut name_len,
            domain_buf.as_mut_ptr(),
            &mut domain_len,
            &mut sid_type,
        );
        if ok != 0 {
            let name = from_wide_buf(&name_buf[..name_len as usize]);
            let domain = from_wide_buf(&domain_buf[..domain_len as usize]);
            result.user = if name.is_empty() && !domain.is_empty() && pid == 4 {
                "SYSTEM".to_string()
            } else {
                name
            };
            result.full = if domain.is_empty() {
                result.user.clone()
            } else {
                format!("{domain}\\{}", result.user)
            };
        }
    }
    result
}

#[derive(Clone, Copy)]
struct ProcPrev {
    start_time: u64,
    cpu_secs: f64,
    io_read: u64,
    io_write: u64,
}

// ---------------------------------------------------------------------------
// Services, startup, WTS users
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct ServiceMeta {
    description: String,
    start_type: ServiceStartType,
    account: String,
    path: String,
}

fn service_state_from_u32(state: u32) -> ServiceState {
    ServiceState::from_raw(state)
}

fn query_service_status(handle: SC_HANDLE) -> Option<SERVICE_STATUS_PROCESS> {
    let mut status: SERVICE_STATUS_PROCESS = unsafe { zeroed() };
    let mut needed = 0u32;
    let ok = unsafe {
        QueryServiceStatusEx(
            handle,
            SC_STATUS_PROCESS_INFO,
            &mut status as *mut SERVICE_STATUS_PROCESS as *mut u8,
            size_of::<SERVICE_STATUS_PROCESS>() as u32,
            &mut needed,
        )
    };
    if ok != 0 {
        Some(status)
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// Backend
// ---------------------------------------------------------------------------

pub struct WindowsBackend {
    pdh: PdhCollector,
    system: SystemStatic,
    prev_proc: HashMap<u32, ProcPrev>,
    prev_sample: Option<Instant>,
    prev_net: HashMap<u32, (u64, u64)>,
    prev_net_time: Option<Instant>,
    meta_cache: HashMap<String, FileMeta>,
    user_cache: HashMap<u32, UserCache>,
    service_meta: HashMap<String, ServiceMeta>,
    history: HashMap<String, AppHistoryEntry>,
    current_session_id: u32,
}

impl WindowsBackend {
    pub fn new() -> Self {
        let system = collect_system_static();
        let mut current_session_id = 0u32;
        unsafe {
            ProcessIdToSessionId(GetCurrentProcessId(), &mut current_session_id);
        }
        Self {
            pdh: PdhCollector::new(),
            system,
            prev_proc: HashMap::new(),
            prev_sample: None,
            prev_net: HashMap::new(),
            prev_net_time: None,
            meta_cache: HashMap::new(),
            user_cache: HashMap::new(),
            service_meta: HashMap::new(),
            history: HashMap::new(),
            current_session_id,
        }
    }

    fn query_process(
        &mut self,
        raw: &RawProc,
        windows: &HashMap<u32, WindowInfo>,
        pdh: &PdhData,
        dt: f64,
        new_prev: &mut HashMap<u32, ProcPrev>,
    ) -> ProcessInfo {
        let mut info = ProcessInfo {
            pid: raw.pid,
            parent_pid: raw.parent_pid,
            name: raw.name.clone(),
            title: String::new(),
            path: String::new(),
            description: String::new(),
            publisher: String::new(),
            user: String::new(),
            user_full: String::new(),
            session_id: 0,
            is_app: false,
            hwnd: 0,
            status: ProcessStatus::Running,
            cpu: 0.0,
            memory: 0,
            private_bytes: 0,
            disk_read_bps: 0,
            disk_write_bps: 0,
            network_bps: 0,
            gpu: 0.0,
            gpu_memory: 0,
            threads: raw.threads,
            handles: 0,
            priority: Priority::Unknown,
            start_time_unix: 0,
            cpu_time_secs: 0.0,
            io_read_bytes: 0,
            io_write_bytes: 0,
            affinity_mask: 0,
            is_efficiency: false,
            is_elevated: false,
        };

        if let Some(win) = windows.get(&raw.pid) {
            info.is_app = true;
            info.hwnd = win.hwnd;
            info.title = win.title.clone();
            if win.not_responding {
                info.status = ProcessStatus::NotResponding;
            }
        }

        if let Some(&(gpu, gpu_mem)) = pdh.gpu_proc.get(&raw.pid) {
            info.gpu = gpu;
            info.gpu_memory = gpu_mem;
        }

        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, 0, raw.pid) };
        let handle = if handle.is_null() {
            unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, raw.pid) }
        } else {
            handle
        };
        let handle = OwnedHandle(handle);

        let mut start_time = 0u64;
        let mut cpu_secs = 0.0f64;
        let mut io_read = 0u64;
        let mut io_write = 0u64;

        if !handle.0.is_null() {
            let h = handle.0;
            info.path = query_image_path(h);

            unsafe {
                let mut creation: FILETIME = zeroed();
                let mut exit: FILETIME = zeroed();
                let mut kernel: FILETIME = zeroed();
                let mut user: FILETIME = zeroed();
                if GetProcessTimes(h, &mut creation, &mut exit, &mut kernel, &mut user) != 0 {
                    let creation_ticks = filetime_to_u64(&creation);
                    let cpu_ticks = filetime_to_u64(&kernel).saturating_add(filetime_to_u64(&user));
                    start_time = creation_ticks / 10_000_000;
                    // FILETIME epoch starts in 1601.
                    info.start_time_unix = start_time.saturating_sub(11_644_473_600);
                    cpu_secs = cpu_ticks as f64 / 10_000_000.0;
                }
                let mut io: IO_COUNTERS = zeroed();
                if GetProcessIoCounters(h, &mut io) != 0 {
                    io_read = io.ReadTransferCount;
                    io_write = io.WriteTransferCount;
                }
                let mut handle_count = 0u32;
                if GetProcessHandleCount(h, &mut handle_count) != 0 {
                    info.handles = handle_count;
                }
            }
            info.cpu_time_secs = cpu_secs;
            info.io_read_bytes = io_read;
            info.io_write_bytes = io_write;

            let class = unsafe { GetPriorityClass(h) };
            info.priority = priority_from_class(class);

            unsafe {
                let mut proc_mask: usize = 0;
                let mut sys_mask: usize = 0;
                if GetProcessAffinityMask(h, &mut proc_mask, &mut sys_mask) != 0 {
                    info.affinity_mask = proc_mask as u64;
                }
                let mut pts: PROCESS_POWER_THROTTLING_STATE = zeroed();
                if GetProcessInformation(
                    h,
                    ProcessPowerThrottling,
                    &mut pts as *mut _ as *mut c_void,
                    size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
                ) != 0
                {
                    info.is_efficiency = pts.StateMask & PROCESS_POWER_THROTTLING_EXECUTION_SPEED != 0;
                }
                let mut sid = 0u32;
                if ProcessIdToSessionId(raw.pid, &mut sid) != 0 {
                    info.session_id = sid;
                }
            }

            let (mut working_set, mut private) = memory_counters(h);
            if working_set == 0 {
                let setup_handle =
                    unsafe { OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, 0, raw.pid) };
                if !setup_handle.is_null() {
                    let setup_handle = OwnedHandle(setup_handle);
                    let (ws, pv) = memory_counters(setup_handle.0);
                    working_set = ws;
                    private = pv;
                }
            }
            info.memory = working_set;
            info.private_bytes = private;

            let cached = self.user_cache.get(&raw.pid).filter(|c| c.start_time == start_time).cloned();
            let user_info = match cached {
                Some(c) => c,
                None => {
                    let fresh = query_process_user(h, raw.pid, start_time);
                    self.user_cache.insert(raw.pid, fresh.clone());
                    fresh
                }
            };
            info.user = user_info.user;
            info.user_full = user_info.full;
            info.is_elevated = user_info.elevated;

            if !info.path.is_empty() {
                let (description, publisher) = cached_file_meta(&mut self.meta_cache, &info.path);
                info.description = description;
                info.publisher = publisher;
            }
        }

        if dt > 0.0 {
            if let Some(prev) = self.prev_proc.get(&raw.pid) {
                if prev.start_time == start_time {
                    let logical = self.system.logical_cpus.max(1) as f64;
                    let delta_cpu = (cpu_secs - prev.cpu_secs).max(0.0);
                    info.cpu = ((delta_cpu / (dt * logical)) * 100.0) as f32;
                    info.disk_read_bps = ((io_read.saturating_sub(prev.io_read)) as f64 / dt) as u64;
                    info.disk_write_bps =
                        ((io_write.saturating_sub(prev.io_write)) as f64 / dt) as u64;
                }
            }
        }

        new_prev.insert(
            raw.pid,
            ProcPrev {
                start_time,
                cpu_secs,
                io_read,
                io_write,
            },
        );
        if raw.pid == 0 {
            info.name = "System Idle Process".to_string();
        }
        info
    }

    fn sample_network(&mut self, now: Instant) -> Vec<NetworkInfo> {
        let mut result = Vec::new();
        let dt = self
            .prev_net_time
            .map(|prev| now.duration_since(prev).as_secs_f64().clamp(0.05, 30.0))
            .unwrap_or(0.0);
        let mut new_prev: HashMap<u32, (u64, u64)> = HashMap::new();
        unsafe {
            let mut table: *mut MIB_IF_TABLE2 = null_mut();
            if GetIfTable2(&mut table) != NO_ERROR || table.is_null() {
                return result;
            }
            let count = (*table).NumEntries as usize;
            let rows = slice::from_raw_parts((*table).Table.as_ptr(), count);
            for row in rows {
                if row.OperStatus != 1 || row.Type == IF_TYPE_SOFTWARE_LOOPBACK {
                    continue;
                }
                let alias = from_wide_buf(&row.Alias);
                let description = from_wide_buf(&row.Description);
                if alias.is_empty() && description.is_empty() {
                    continue;
                }
                let (in_octets, out_octets) = (row.InOctets, row.OutOctets);
                let (mut rx, mut tx) = (0.0f64, 0.0f64);
                if dt > 0.0 {
                    if let Some(&(prev_in, prev_out)) = self.prev_net.get(&row.InterfaceIndex) {
                        rx = in_octets.saturating_sub(prev_in) as f64 * 8.0 / dt;
                        tx = out_octets.saturating_sub(prev_out) as f64 * 8.0 / dt;
                    }
                }
                new_prev.insert(row.InterfaceIndex, (in_octets, out_octets));
                result.push(NetworkInfo {
                    name: if alias.is_empty() {
                        description.clone()
                    } else {
                        alias
                    },
                    description,
                    received_bps: rx,
                    sent_bps: tx,
                    link_speed_bps: row.ReceiveLinkSpeed.max(row.TransmitLinkSpeed),
                });
            }
            FreeMibTable(table as *const c_void);
        }
        result.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        self.prev_net = new_prev;
        self.prev_net_time = Some(now);
        result
    }

    fn refresh_service_meta(&mut self, scm: SC_HANDLE, name: &str) -> Option<ServiceMeta> {
        let name_w = to_wide(name);
        let service = unsafe { OpenServiceW(scm, name_w.as_ptr(), SERVICE_QUERY_CONFIG) };
        if service.is_null() {
            return None;
        }
        let service = OwnedScHandle(service);
        let mut buf = vec![0u64; 512];
        let mut needed = 0u32;
        let mut ok = unsafe {
            QueryServiceConfigW(
                service.0,
                buf.as_mut_ptr() as *mut QUERY_SERVICE_CONFIGW,
                (buf.len() * 8) as u32,
                &mut needed,
            )
        };
        if ok == 0 && needed as usize > buf.len() * 8 {
            buf.resize((needed as usize).div_ceil(8) + 8, 0);
            needed = 0;
            ok = unsafe {
                QueryServiceConfigW(
                    service.0,
                    buf.as_mut_ptr() as *mut QUERY_SERVICE_CONFIGW,
                    (buf.len() * 8) as u32,
                    &mut needed,
                )
            };
        }
        if ok == 0 {
            return None;
        }
        let config = unsafe { &*(buf.as_ptr() as *const QUERY_SERVICE_CONFIGW) };
        let path = unsafe { pwstr_to_string(config.lpBinaryPathName) };
        let account = unsafe { pwstr_to_string(config.lpServiceStartName) };
        let start_type = ServiceStartType::from_raw(config.dwStartType);

        let mut desc_buf = vec![0u64; 256];
        let mut desc_needed = 0u32;
        let mut desc = String::new();
        let mut ok = unsafe {
            QueryServiceConfig2W(
                service.0,
                SERVICE_CONFIG_DESCRIPTION,
                desc_buf.as_mut_ptr() as *mut u8,
                (desc_buf.len() * 8) as u32,
                &mut desc_needed,
            )
        };
        if ok == 0 && desc_needed as usize > desc_buf.len() * 8 {
            desc_buf.resize((desc_needed as usize).div_ceil(8) + 8, 0);
            desc_needed = 0;
            ok = unsafe {
                QueryServiceConfig2W(
                    service.0,
                    SERVICE_CONFIG_DESCRIPTION,
                    desc_buf.as_mut_ptr() as *mut u8,
                    (desc_buf.len() * 8) as u32,
                    &mut desc_needed,
                )
            };
        }
        if ok != 0 {
            let desc_ptr = desc_buf.as_ptr() as *const SERVICE_DESCRIPTIONW;
            unsafe {
                desc = pwstr_to_string((*desc_ptr).lpDescription);
            }
        }

        Some(ServiceMeta {
            description: desc,
            start_type,
            account,
            path,
        })
    }

    fn enum_services(&mut self) -> Vec<ServiceInfo> {
        let mut out = Vec::new();
        unsafe {
            let scm = OpenSCManagerW(
                null(),
                null(),
                SC_MANAGER_ENUMERATE_SERVICE | SC_MANAGER_CONNECT,
            );
            if scm.is_null() {
                return out;
            }
            let scm = OwnedScHandle(scm);

            let mut buf = vec![0u64; 4096];
            let mut needed = 0u32;
            let mut returned = 0u32;
            let mut resume = 0u32;
            let mut ok = EnumServicesStatusExW(
                scm.0,
                SC_ENUM_PROCESS_INFO,
                SERVICE_WIN32,
                SERVICE_STATE_ALL,
                buf.as_mut_ptr() as *mut u8,
                (buf.len() * 8) as u32,
                &mut needed,
                &mut returned,
                &mut resume,
                null(),
            );
            if ok == 0 && GetLastError() == ERROR_MORE_DATA && needed > 0 {
                buf = vec![0u64; (needed as usize).div_ceil(8) + 64];
                resume = 0;
                returned = 0;
                needed = 0;
                ok = EnumServicesStatusExW(
                    scm.0,
                    SC_ENUM_PROCESS_INFO,
                    SERVICE_WIN32,
                    SERVICE_STATE_ALL,
                    buf.as_mut_ptr() as *mut u8,
                    (buf.len() * 8) as u32,
                    &mut needed,
                    &mut returned,
                    &mut resume,
                    null(),
                );
            }
            if ok == 0 {
                return out;
            }
            let items = slice::from_raw_parts(
                buf.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW,
                returned as usize,
            );
            let names: Vec<(String, String, u32, u32)> = items
                .iter()
                .map(|item| {
                    (
                        pwstr_to_string(item.lpServiceName),
                        pwstr_to_string(item.lpDisplayName),
                        item.ServiceStatusProcess.dwCurrentState,
                        item.ServiceStatusProcess.dwProcessId,
                    )
                })
                .collect();
            for (name, display_name, state_raw, pid) in names {
                let meta = if let Some(meta) = self.service_meta.get(&name) {
                    meta.clone()
                } else if let Some(meta) = self.refresh_service_meta(scm.0, &name) {
                    self.service_meta.insert(name.clone(), meta.clone());
                    meta
                } else {
                    ServiceMeta {
                        description: String::new(),
                        start_type: ServiceStartType::Unknown,
                        account: String::new(),
                        path: String::new(),
                    }
                };
                out.push(ServiceInfo {
                    name,
                    display_name,
                    description: meta.description,
                    state: service_state_from_u32(state_raw),
                    start_type: meta.start_type,
                    pid,
                    account: meta.account,
                    path: meta.path,
                });
            }
        }
        out.sort_by(|a, b| a.sorted_name().to_lowercase().cmp(&b.sorted_name().to_lowercase()));
        out
    }

    fn enum_startup(&mut self) -> Vec<StartupEntry> {
        let mut entries: Vec<StartupEntry> = Vec::new();

        // Registry Run keys.
        for source in [
            StartupSource::RegistryHkcu,
            StartupSource::RegistryHklm,
            StartupSource::RegistryHklmWow64,
        ] {
            let (root, run_subkey) = match source {
                StartupSource::RegistryHkcu => (
                    HKEY_CURRENT_USER,
                    r"Software\Microsoft\Windows\CurrentVersion\Run",
                ),
                StartupSource::RegistryHklm => (
                    HKEY_LOCAL_MACHINE,
                    r"Software\Microsoft\Windows\CurrentVersion\Run",
                ),
                StartupSource::RegistryHklmWow64 => (
                    HKEY_LOCAL_MACHINE,
                    r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run",
                ),
                _ => continue,
            };
            let run_subkey_w = to_wide(run_subkey);
            let mut hkey: HKEY = null_mut();
            let rc = unsafe { RegOpenKeyExW(root, run_subkey_w.as_ptr(), 0, KEY_READ, &mut hkey) };
            if rc != ERROR_SUCCESS {
                continue;
            }
            let hkey = OwnedHkey(hkey);
            let (approval_root, approval_key) = startup_approval_location(source);
            let approval_key_w = to_wide(approval_key);
            let mut index = 0u32;
            loop {
                let mut name_buf = vec![0u16; 1024];
                let mut data_buf = vec![0u16; 16_384];
                let mut name_len = name_buf.len() as u32;
                let mut data_len = (data_buf.len() * 2) as u32;
                let mut value_type: u32 = 0;
                let rc = unsafe {
                    RegEnumValueW(
                        hkey.0,
                        index,
                        name_buf.as_mut_ptr(),
                        &mut name_len,
                        null(),
                        &mut value_type,
                        data_buf.as_mut_ptr() as *mut u8,
                        &mut data_len,
                    )
                };
                index = index.saturating_add(1);
                if rc == ERROR_MORE_DATA {
                    continue;
                }
                if rc != ERROR_SUCCESS {
                    break;
                }
                if value_type != REG_SZ && value_type != REG_EXPAND_SZ {
                    continue;
                }
                let name = from_wide_buf(&name_buf[..(name_len as usize).min(name_buf.len())]);
                if name.is_empty() {
                    continue;
                }
                let chars = (data_len as usize / 2).min(data_buf.len());
                let command_raw = from_wide_buf(&data_buf[..chars]);
                if command_raw.trim().is_empty() {
                    continue;
                }
                let command = expand_env(&command_raw);
                let target_path = extract_executable(&command);
                let publisher = cached_file_meta(&mut self.meta_cache, &target_path).1;
                let enabled = startup_is_enabled(approval_root, &approval_key_w, &name);
                let impact = startup_impact(enabled, &publisher, source);
                entries.push(StartupEntry {
                    id: startup_id(source, &name),
                    name,
                    command,
                    location: format!("{} — {run_subkey}", source.label()),
                    publisher,
                    enabled,
                    impact,
                    source,
                    target_path,
                });
            }
        }

        // Startup folders.
        for source in [
            StartupSource::StartupFolderUser,
            StartupSource::StartupFolderCommon,
        ] {
            let env_key = match source {
                StartupSource::StartupFolderUser => "APPDATA",
                _ => "PROGRAMDATA",
            };
            let base = std::env::var(env_key).unwrap_or_default();
            if base.is_empty() {
                continue;
            }
            let folder = Path::new(&base)
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs")
                .join("Startup");
            let Ok(read_dir) = std::fs::read_dir(&folder) else {
                continue;
            };
            let (approval_root, approval_key) = startup_approval_location(source);
            let approval_key_w = to_wide(approval_key);
            for item in read_dir.flatten() {
                let path = item.path();
                let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                if file_name.eq_ignore_ascii_case("desktop.ini") {
                    continue;
                }
                if !item.file_type().map(|t| t.is_file()).unwrap_or(false) {
                    continue;
                }
                let target_path = path.to_string_lossy().to_string();
                let publisher = cached_file_meta(&mut self.meta_cache, &target_path).1;
                let enabled = startup_is_enabled(approval_root, &approval_key_w, file_name);
                let impact = startup_impact(enabled, &publisher, source);
                let name = file_name.trim_end_matches(".lnk").to_string();
                entries.push(StartupEntry {
                    id: startup_id(source, file_name),
                    name,
                    command: target_path.clone(),
                    location: folder.to_string_lossy().to_string(),
                    publisher,
                    enabled,
                    impact,
                    source,
                    target_path,
                });
            }
        }

        entries.sort_by(|a, b| {
            b.enabled
                .cmp(&a.enabled)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        entries
    }

    fn build_users(&self, processes: &[ProcessInfo]) -> Vec<UserSession> {
        let mut sessions: Vec<UserSession> = Vec::new();
        unsafe {
            let mut info: *mut WTS_SESSION_INFOW = null_mut();
            let mut count = 0u32;
            if WTSEnumerateSessionsW(WTS_CURRENT_SERVER_HANDLE, 0, 1, &mut info, &mut count) == 0
                || info.is_null()
            {
                return sessions;
            }
            let list = slice::from_raw_parts(info, count as usize);
            let mut raw_sessions: Vec<(u32, String, u32, String)> = Vec::new();
            for s in list {
                let user = wts_query_string(s.SessionId, WTSUserName);
                if user.is_empty() {
                    continue;
                }
                let domain = wts_query_string(s.SessionId, WTSDomainName);
                let station = if s.pWinStationName.is_null() {
                    String::new()
                } else {
                    pwstr_to_string(s.pWinStationName)
                };
                raw_sessions.push((s.SessionId, domain, s.State as u32, station));
                let _ = &user;
            }
            WTSFreeMemory(info as *mut c_void);
            for (session_id, domain, state, station) in raw_sessions {
                let user = wts_query_string(session_id, WTSUserName);
                let mut cpu = 0.0f32;
                let mut memory = 0u64;
                let mut disk = 0u64;
                let mut proc_count = 0u32;
                for p in processes.iter().filter(|p| p.session_id == session_id) {
                    cpu += p.cpu;
                    memory = memory.saturating_add(p.memory);
                    disk = disk.saturating_add(p.disk_bps());
                    proc_count += 1;
                }
                sessions.push(UserSession {
                    session_id,
                    user,
                    domain,
                    state: SessionState::from_raw(state),
                    name: station,
                    cpu,
                    memory,
                    disk_bps: disk,
                    processes: proc_count,
                });
            }
        }
        sessions.sort_by_key(|s| (s.state != SessionState::Active, s.session_id));
        sessions
    }
}

fn wts_query_string(session_id: u32, class: i32) -> String {
    unsafe {
        let mut buf: PWSTR = null_mut();
        let mut bytes = 0u32;
        if WTSQuerySessionInformationW(
            WTS_CURRENT_SERVER_HANDLE,
            session_id,
            class,
            &mut buf,
            &mut bytes,
        ) == 0
            || buf.is_null()
        {
            return String::new();
        }
        let chars = (bytes as usize / 2).min(1024);
        let mut s = String::new();
        for i in 0..chars {
            let c = *buf.add(i);
            if c == 0 {
                break;
            }
            s.push(char::from_u32(c as u32).unwrap_or('\u{fffd}'));
        }
        WTSFreeMemory(buf as *mut c_void);
        s
    }
}

fn startup_source_tag(source: StartupSource) -> &'static str {
    match source {
        StartupSource::RegistryHkcu => "hkcu-run",
        StartupSource::RegistryHklm => "hklm-run",
        StartupSource::RegistryHklmWow64 => "hklm-run32",
        StartupSource::StartupFolderUser => "user-folder",
        StartupSource::StartupFolderCommon => "common-folder",
    }
}

fn startup_approval_location(source: StartupSource) -> (HKEY, &'static str) {
    match source {
        StartupSource::RegistryHkcu => (
            HKEY_CURRENT_USER,
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
        ),
        StartupSource::RegistryHklm => (
            HKEY_LOCAL_MACHINE,
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
        ),
        StartupSource::RegistryHklmWow64 => (
            HKEY_LOCAL_MACHINE,
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run32",
        ),
        StartupSource::StartupFolderUser => (
            HKEY_CURRENT_USER,
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder",
        ),
        StartupSource::StartupFolderCommon => (
            HKEY_LOCAL_MACHINE,
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder",
        ),
    }
}

fn startup_id(source: StartupSource, value_name: &str) -> String {
    let root = if startup_approval_location(source).0 == HKEY_CURRENT_USER {
        "HKCU"
    } else {
        "HKLM"
    };
    format!(
        "{}|{}|{}|{}",
        startup_source_tag(source),
        root,
        startup_approval_location(source).1,
        value_name
    )
}

fn startup_is_enabled(root: HKEY, approval_key_w: &[u16], value_name: &str) -> bool {
    let value_w = to_wide(value_name);
    let mut data = [0u8; 16];
    let mut len = data.len() as u32;
    let mut ty: u32 = 0;
    let rc = unsafe {
        RegGetValueW(
            root,
            approval_key_w.as_ptr(),
            value_w.as_ptr(),
            RRF_RT_REG_BINARY,
            &mut ty,
            data.as_mut_ptr() as *mut c_void,
            &mut len,
        )
    };
    if rc == ERROR_SUCCESS && len >= 1 {
        (data[0] & 1) == 0
    } else {
        true
    }
}

fn startup_impact(enabled: bool, publisher: &str, source: StartupSource) -> &'static str {
    if !enabled {
        return "None";
    }
    let publisher = publisher.to_ascii_lowercase();
    if publisher.contains("microsoft")
        || matches!(
            source,
            StartupSource::StartupFolderUser | StartupSource::StartupFolderCommon
        )
    {
        "Low"
    } else {
        "Medium"
    }
}

fn extract_executable(command: &str) -> String {
    let trimmed = command.trim();
    let token = if let Some(rest) = trimmed.strip_prefix('"') {
        rest.split('"').next().unwrap_or("")
    } else {
        trimmed.split_whitespace().next().unwrap_or("")
    };
    expand_env(token)
}

fn reg_write_binary(root: HKEY, subkey: &str, value_name: &str, data: &[u8]) -> Result<(), u32> {
    let subkey_w = to_wide(subkey);
    let value_w = to_wide(value_name);
    let mut hkey: HKEY = null_mut();
    let mut disposition: u32 = 0;
    let rc = unsafe {
        RegCreateKeyExW(
            root,
            subkey_w.as_ptr(),
            0,
            null(),
            0,
            KEY_SET_VALUE,
            null(),
            &mut hkey,
            &mut disposition,
        )
    };
    if rc != ERROR_SUCCESS {
        return Err(rc);
    }
    let hkey = OwnedHkey(hkey);
    let rc = unsafe {
        RegSetValueExW(
            hkey.0,
            value_w.as_ptr(),
            0,
            REG_BINARY,
            data.as_ptr(),
            data.len() as u32,
        )
    };
    if rc == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(rc)
    }
}

fn is_critical_process(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "system"
            | "system idle process"
            | "idle"
            | "registry"
            | "memory compression"
            | "secure system"
            | "smss.exe"
            | "csrss.exe"
            | "wininit.exe"
            | "services.exe"
            | "lsass.exe"
            | "winlogon.exe"
    )
}

fn terminate_pid(pid: u32) -> Result<(), String> {
    if pid == 0 || pid == 4 {
        return Err("This is a system process and cannot be ended.".to_string());
    }
    let current = unsafe { GetCurrentProcessId() };
    if pid == current {
        return Err("RustyFytmg does not end its own process.".to_string());
    }
    unsafe {
        let handle = OpenProcess(
            PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION | 0x0010_0000, // SYNCHRONIZE
            0,
            pid,
        );
        if handle.is_null() {
            return Err(last_err("Cannot open process for termination"));
        }
        let handle = OwnedHandle(handle);
        if TerminateProcess(handle.0, 1) == 0 {
            return Err(last_err("TerminateProcess failed"));
        }
        let _ = WaitForSingleObject(handle.0, 4_000);
    }
    Ok(())
}

fn wait_process_exit(pid: u32, timeout_ms: u32) -> bool {
    unsafe {
        let handle = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | 0x0010_0000, // SYNCHRONIZE
            0,
            pid,
        );
        if handle.is_null() {
            return true;
        }
        let handle = OwnedHandle(handle);
        WaitForSingleObject(handle.0, timeout_ms) == WAIT_OBJECT_0
    }
}

fn process_tree_pids(root_pid: u32) -> Vec<u32> {
    let procs = snapshot_processes();
    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
    for p in &procs {
        if p.pid != p.parent_pid {
            children.entry(p.parent_pid).or_default().push(p.pid);
        }
    }
    let mut order = Vec::new();
    let mut stack = vec![root_pid];
    let mut seen = std::collections::HashSet::new();
    while let Some(pid) = stack.pop() {
        if !seen.insert(pid) {
            continue;
        }
        order.push(pid);
        if let Some(kids) = children.get(&pid) {
            for &kid in kids {
                stack.push(kid);
            }
        }
    }
    // Children first so parents cannot respawn them.
    order.reverse();
    order
}

fn end_task_action(pid: u32, hwnd: i64, name: &str) -> (String, bool) {
    if is_critical_process(name) {
        return (
            format!("Refused: '{name}' is a protected Windows process."),
            true,
        );
    }
    if hwnd != 0 && unsafe { IsWindow(hwnd as HWND) != 0 } {
        unsafe {
            PostMessageW(hwnd as HWND, WM_CLOSE, 0, 0);
        }
        if wait_process_exit(pid, 700) {
            return (format!("Ended {name} (PID {pid})."), false);
        }
    }
    match terminate_pid(pid) {
        Ok(()) => (format!("Ended {name} (PID {pid})."), false),
        Err(e) => (format!("Could not end {name}: {e}"), true),
    }
}

fn service_handle(scm: SC_HANDLE, name: &str, access: u32) -> Result<OwnedScHandle, String> {
    let name_w = to_wide(name);
    let handle = unsafe { OpenServiceW(scm, name_w.as_ptr(), access) };
    if handle.is_null() {
        Err(last_err(&format!("Cannot open service '{name}'")))
    } else {
        Ok(OwnedScHandle(handle))
    }
}

fn wait_service_state(handle: SC_HANDLE, target: u32, timeout: Duration) -> Result<(), String> {
    let start = Instant::now();
    loop {
        let status = query_service_status(handle).ok_or_else(|| "Cannot query service status.".to_string())?;
        if status.dwCurrentState == target {
            return Ok(());
        }
        if target == 4 && status.dwCurrentState == 1 {
            return Err("The service stopped before it finished starting.".to_string());
        }
        if start.elapsed() >= timeout {
            return Err("Timed out while waiting for the service to change state.".to_string());
        }
        thread::sleep(Duration::from_millis(150));
    }
}

fn run_service_action(name: &str, action: ServiceAction) -> (String, bool) {
    let verb = action.verb();
    let result: Result<String, String> = (|| {
        unsafe {
            let scm = OpenSCManagerW(null(), null(), SC_MANAGER_CONNECT);
            if scm.is_null() {
                return Err(last_err("Cannot open Service Control Manager"));
            }
            let scm = OwnedScHandle(scm);
            let access = SERVICE_START
                | SERVICE_STOP
                | SERVICE_PAUSE_CONTINUE
                | SERVICE_QUERY_STATUS;
            let service = service_handle(scm.0, name, access)?;
            let current = query_service_status(service.0)
                .ok_or_else(|| "Cannot query service status.".to_string())?
                .dwCurrentState;

            let start = |h: SC_HANDLE| -> Result<(), String> {
                let ok = StartServiceW(h, 0, null());
                if ok == 0 {
                    let code = GetLastError();
                    if code == 1056 {
                        return Ok(());
                    }
                    return Err(format!("StartService failed: {}", win_err(code)));
                }
                wait_service_state(h, 4, Duration::from_secs(15))
            };
            let stop = |h: SC_HANDLE| -> Result<(), String> {
                let mut status: SERVICE_STATUS = zeroed();
                let ok = ControlService(h, SERVICE_CONTROL_STOP, &mut status);
                if ok == 0 {
                    let code = GetLastError();
                    if code == 1062 {
                        return Ok(());
                    }
                    return Err(format!("Stop control failed: {}", win_err(code)));
                }
                wait_service_state(h, 1, Duration::from_secs(15))
            };

            match action {
                ServiceAction::Start => {
                    if current == 4 {
                        Ok(format!("Service '{name}' is already running."))
                    } else {
                        start(service.0).map(|_| format!("Service '{name}' started."))
                    }
                }
                ServiceAction::Stop => {
                    if current == 1 {
                        Ok(format!("Service '{name}' is already stopped."))
                    } else {
                        stop(service.0).map(|_| format!("Service '{name}' stopped."))
                    }
                }
                ServiceAction::Restart => {
                    if current != 1 {
                        stop(service.0)?;
                    }
                    start(service.0).map(|_| format!("Service '{name}' restarted."))
                }
                ServiceAction::Pause => {
                    if current != 4 {
                        Err("Only a running service can be paused.".to_string())
                    } else {
                        let mut status: SERVICE_STATUS = zeroed();
                        if ControlService(service.0, SERVICE_CONTROL_PAUSE, &mut status) == 0 {
                            Err(last_err("Pause control failed"))
                        } else {
                            wait_service_state(service.0, 7, Duration::from_secs(10))
                                .map(|_| format!("Service '{name}' paused."))
                        }
                    }
                }
                ServiceAction::Resume => {
                    if current != 7 {
                        Err("Only a paused service can be resumed.".to_string())
                    } else {
                        let mut status: SERVICE_STATUS = zeroed();
                        if ControlService(service.0, SERVICE_CONTROL_CONTINUE, &mut status) == 0 {
                            Err(last_err("Resume control failed"))
                        } else {
                            wait_service_state(service.0, 4, Duration::from_secs(10))
                                .map(|_| format!("Service '{name}' resumed."))
                        }
                    }
                }
            }
        }
    })();
    match result {
        Ok(msg) => (msg, false),
        Err(e) => (format!("Could not {verb} service '{name}': {e}"), true),
    }
}

fn change_service_start_type(name: &str, start_type: ServiceStartType) -> (String, bool) {
    let result: Result<(), String> = (|| unsafe {
        let scm = OpenSCManagerW(null(), null(), SC_MANAGER_CONNECT);
        if scm.is_null() {
            return Err(last_err("Cannot open Service Control Manager"));
        }
        let scm = OwnedScHandle(scm);
        let service = service_handle(scm.0, name, SERVICE_CHANGE_CONFIG)?;
        let ok = ChangeServiceConfigW(
            service.0,
            SERVICE_NO_CHANGE,
            start_type.raw(),
            SERVICE_NO_CHANGE,
            null(),
            null(),
            null_mut(),
            null(),
            null(),
            null(),
            null(),
        );
        if ok == 0 {
            Err(last_err("ChangeServiceConfig failed"))
        } else {
            Ok(())
        }
    })();
    match result {
        Ok(()) => (
            format!(
                "Startup type of service '{name}' set to {}.",
                start_type.label()
            ),
            false,
        ),
        Err(e) => (
            format!("Could not change startup type of '{name}': {e}"),
            true,
        ),
    }
}

fn parse_startup_id(id: &str) -> Option<(String, String, String)> {
    let mut parts = id.splitn(4, '|');
    let _tag = parts.next()?;
    let root = parts.next()?.to_string();
    let key = parts.next()?.to_string();
    let value = parts.next()?.to_string();
    Some((root, key, value))
}

fn create_dump_action(pid: u32, name: &str) -> (String, bool) {
    let safe_name: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let now = crate::format::now_unix_secs();
    let path = std::env::temp_dir().join(format!("{safe_name}.{pid}.{now}.DMP"));
    let file = match std::fs::File::create(&path) {
        Ok(f) => f,
        Err(e) => return (format!("Cannot create dump file: {e}"), true),
    };
    let result: Result<(), String> = (|| unsafe {
        let handle = OpenProcess(
            PROCESS_QUERY_INFORMATION
                | PROCESS_VM_READ
                | 0x0040 // PROCESS_DUP_HANDLE
                | 0x0008 // PROCESS_VM_OPERATION
                | 0x0010_0000, // SYNCHRONIZE
            0,
            pid,
        );
        if handle.is_null() {
            return Err(last_err("Cannot open process for dump"));
        }
        let handle = OwnedHandle(handle);
        let ok = MiniDumpWriteDump(
            handle.0,
            pid,
            file.as_raw_handle() as HANDLE,
            MiniDumpWithFullMemory as MINIDUMP_TYPE,
            null(),
            null(),
            null(),
        );
        if ok == 0 {
            Err(last_err("MiniDumpWriteDump failed"))
        } else {
            Ok(())
        }
    })();
    drop(file);
    match result {
        Ok(()) => (format!("Dump saved to {}", path.display()), false),
        Err(e) => {
            let _ = std::fs::remove_file(&path);
            (format!("Could not create dump: {e}"), true)
        }
    }
}

fn memory_info(page_size_fallback: u64) -> (u64, u64, u64, u64, u64, u64, u64, u64) {
    unsafe {
        let mut mem: MEMORYSTATUSEX = zeroed();
        mem.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        GlobalMemoryStatusEx(&mut mem);
        let total = mem.ullTotalPhys;
        let avail = mem.ullAvailPhys;
        let mut perf: PERFORMANCE_INFORMATION = zeroed();
        perf.cb = size_of::<PERFORMANCE_INFORMATION>() as u32;
        GetPerformanceInfo(&mut perf, size_of::<PERFORMANCE_INFORMATION>() as u32);
        let page = if perf.PageSize > 0 {
            perf.PageSize as u64
        } else {
            page_size_fallback.max(4096)
        };
        (
            total,
            avail,
            perf.CommitTotal as u64 * page,
            perf.CommitLimit as u64 * page,
            perf.SystemCache as u64 * page,
            perf.KernelPaged as u64 * page,
            perf.KernelNonpaged as u64 * page,
            page,
        )
    }
}

fn enumerate_volumes() -> Vec<VolumeInfo> {
    let mut volumes = Vec::new();
    for letter in b'C'..=b'Z' {
        let root = format!("{}:\\", letter as char);
        let root_w = to_wide(&root);
        let drive_type = unsafe { GetDriveTypeW(root_w.as_ptr()) };
        if drive_type != 3 {
            continue;
        }
        let mut free_avail = 0u64;
        let mut total = 0u64;
        let mut free = 0u64;
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                root_w.as_ptr(),
                &mut free_avail,
                &mut total,
                &mut free,
            )
        };
        if ok != 0 && total > 0 {
            volumes.push(VolumeInfo {
                mount: format!("{}:", letter as char),
                label: "Local Disk".to_string(),
                fs: String::new(),
                total_bytes: total,
                free_bytes: free,
            });
        }
    }
    volumes
}

impl Backend for WindowsBackend {
    fn sample(&mut self) -> Snapshot {
        let now = Instant::now();
        let dt = self
            .prev_sample
            .map(|prev| now.duration_since(prev).as_secs_f64().clamp(0.05, 60.0))
            .unwrap_or(0.0);
        let pdh = self.pdh.collect();

        let (mem_total, mem_avail, commit_total, commit_limit, cached, paged_pool, nonpaged_pool, page) =
            memory_info(self.system.page_size);

        let mut snap = Snapshot {
            seq: 0,
            collected_ms: crate::format::now_unix_ms(),
            uptime_secs: unsafe { GetTickCount64() / 1000 },
            hostname: self.system.hostname.clone(),
            os_name: self.system.os_name.clone(),
            cpu_name: self.system.cpu_name.clone(),
            cpu_base_mhz: self.system.cpu_base_mhz,
            logical_cpus: if pdh.per_core.is_empty() {
                self.system.logical_cpus
            } else {
                pdh.per_core.len()
            },
            physical_cores: self.system.physical_cores,
            sockets: self.system.sockets,
            virtualization: self.system.virtualization,
            cpu_total: pdh.cpu_total,
            per_core: pdh.per_core.clone(),
            memory_total: mem_total,
            memory_avail: mem_avail,
            memory_used: mem_total.saturating_sub(mem_avail),
            commit_total,
            commit_limit,
            cached_bytes: cached,
            paged_pool,
            nonpaged_pool,
            page_size: page,
            disks: pdh.disks.clone(),
            volumes: enumerate_volumes(),
            gpus: pdh.gpus.clone(),
            networks: self.sample_network(now),
            processes: Vec::new(),
            services: Vec::new(),
            startup: Vec::new(),
            users: Vec::new(),
            app_history: Vec::new(),
            current_session_id: self.current_session_id,
            is_elevated: self.system.is_elevated,
            notice: None,
            demo: false,
        };

        let windows = collect_windows();
        let raw_processes = snapshot_processes();
        let mut new_prev: HashMap<u32, ProcPrev> = HashMap::with_capacity(raw_processes.len());
        let mut processes: Vec<ProcessInfo> = raw_processes
            .iter()
            .map(|raw| self.query_process(raw, &windows, &pdh, dt, &mut new_prev))
            .collect();

        processes.sort_by(|a, b| {
            b.is_app
                .cmp(&a.is_app)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                .then_with(|| a.pid.cmp(&b.pid))
        });

        // App history: accumulate per-app CPU time, disk I/O and peak memory since start.
        let now_secs = crate::format::now_unix_secs();
        for entry in self.history.values_mut() {
            entry.running = false;
            entry.current_pid = None;
        }
        for p in &processes {
            if !p.is_app {
                continue;
            }
            let key = if p.path.is_empty() {
                format!("name:{}", p.name.to_lowercase())
            } else {
                p.path.to_lowercase()
            };
            let prev = self.prev_proc.get(&p.pid);
            let is_new = !self.history.contains_key(&key);
            let entry = self.history.entry(key.clone()).or_insert_with(|| AppHistoryEntry {
                key,
                name: if p.description.is_empty() {
                    p.name.clone()
                } else {
                    p.description.clone()
                },
                publisher: p.publisher.clone(),
                path: p.path.clone(),
                cpu_time_secs: 0.0,
                peak_memory: 0,
                disk_bytes: 0,
                first_seen_unix: now_secs,
                last_seen_unix: now_secs,
                running: true,
                current_pid: Some(p.pid),
                hwnd: p.hwnd,
            });
            if let Some(prev) = prev {
                if prev.start_time == p.start_time_unix && !is_new {
                    entry.cpu_time_secs += (p.cpu_time_secs - prev.cpu_secs).max(0.0);
                    let prev_io = prev.io_read.saturating_add(prev.io_write);
                    let now_io = p.io_read_bytes.saturating_add(p.io_write_bytes);
                    entry.disk_bytes = entry.disk_bytes.saturating_add(now_io.saturating_sub(prev_io));
                }
            }
            entry.peak_memory = entry.peak_memory.max(p.memory);
            entry.last_seen_unix = now_secs;
            entry.running = true;
            entry.current_pid = Some(p.pid);
            if p.hwnd != 0 {
                entry.hwnd = p.hwnd;
            }
            if entry.publisher.is_empty() {
                entry.publisher = p.publisher.clone();
            }
            if entry.path.is_empty() {
                entry.path = p.path.clone();
            }
        }
        let mut history: Vec<AppHistoryEntry> = self.history.values().cloned().collect();
        history.sort_by(|a, b| {
            a.running
                .cmp(&b.running)
                .reverse()
                .then_with(|| {
                    b.cpu_time_secs
                        .partial_cmp(&a.cpu_time_secs)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });

        snap.app_history = history;
        snap.users = self.build_users(&processes);
        snap.processes = processes;
        snap.services = self.enum_services();
        snap.startup = self.enum_startup();

        self.prev_proc = new_prev;
        self.prev_sample = Some(now);
        // Drop cached user data for processes that no longer exist.
        self.user_cache
            .retain(|pid, _| self.prev_proc.contains_key(pid));
        snap
    }

    fn apply(&mut self, action: Action) -> (String, bool) {
        match action {
            Action::EndTask { pid, hwnd, name } => end_task_action(pid, hwnd, &name),
            Action::EndProcess { pid, name } => {
                if is_critical_process(&name) {
                    (
                        format!("Refused: '{name}' is a protected Windows process."),
                        true,
                    )
                } else {
                    match terminate_pid(pid) {
                        Ok(()) => (format!("Ended {name} (PID {pid})."), false),
                        Err(e) => (format!("Could not end {name}: {e}"), true),
                    }
                }
            }
            Action::EndProcessTree { pid, name } => {
                if is_critical_process(&name) {
                    return (
                        format!("Refused: '{name}' is a protected Windows process."),
                        true,
                    );
                }
                let pids = process_tree_pids(pid);
                let mut ok_count = 0usize;
                let mut first_error: Option<String> = None;
                for p in pids {
                    match terminate_pid(p) {
                        Ok(()) => ok_count += 1,
                        Err(e) => {
                            if first_error.is_none() {
                                first_error = Some(e);
                            }
                        }
                    }
                }
                if let Some(err) = first_error {
                    (
                        format!(
                            "Ended {ok_count} process(es) in the tree of {name}. Last error: {err}"
                        ),
                        true,
                    )
                } else {
                    (
                        format!(
                            "Ended process tree for {name} ({ok_count} process(es))."
                        ),
                        false,
                    )
                }
            }
            Action::SetPriority { pid, priority } => {
                let Some(class) = priority_to_class(priority) else {
                    return ("Unknown priority class.".to_string(), true);
                };
                unsafe {
                    let handle = OpenProcess(PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                    if handle.is_null() {
                        return (last_err("Cannot open process to set priority"), true);
                    }
                    let handle = OwnedHandle(handle);
                    if SetPriorityClass(handle.0, class) == 0 {
                        (last_err("SetPriorityClass failed"), true)
                    } else {
                        (
                            format!("Priority set to {} (PID {pid}).", priority.label()),
                            false,
                        )
                    }
                }
            }
            Action::SetAffinity { pid, mask } => {
                if mask == 0 {
                    return ("Select at least one logical processor.".to_string(), true);
                }
                unsafe {
                    let handle = OpenProcess(PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                    if handle.is_null() {
                        return (last_err("Cannot open process to set affinity"), true);
                    }
                    let handle = OwnedHandle(handle);
                    if SetProcessAffinityMask(handle.0, mask as usize) == 0 {
                        (last_err("SetProcessAffinityMask failed"), true)
                    } else {
                        (format!("Affinity updated for PID {pid}."), false)
                    }
                }
            }
            Action::SetEfficiency { pid, enabled } => unsafe {
                let handle = OpenProcess(PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                if handle.is_null() {
                    return (last_err("Cannot open process for Efficiency mode"), true);
                }
                let handle = OwnedHandle(handle);
                let state = PROCESS_POWER_THROTTLING_STATE {
                    Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
                    ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
                    StateMask: if enabled {
                        PROCESS_POWER_THROTTLING_EXECUTION_SPEED
                    } else {
                        0
                    },
                };
                if SetProcessInformation(
                    handle.0,
                    ProcessPowerThrottling,
                    &state as *const _ as *const c_void,
                    size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
                ) == 0
                {
                    return (last_err("This process does not support Efficiency mode"), true);
                }
                let _ = SetPriorityClass(
                    handle.0,
                    if enabled {
                        BELOW_NORMAL_PRIORITY_CLASS
                    } else {
                        NORMAL_PRIORITY_CLASS
                    },
                );
                (
                    format!(
                        "Efficiency mode {} for PID {pid}.",
                        if enabled { "enabled" } else { "disabled" }
                    ),
                    false,
                )
            },
            Action::CreateDump { pid, name } => create_dump_action(pid, &name),
            Action::SwitchTo { hwnd } => unsafe {
                let hwnd = hwnd as HWND;
                if hwnd.is_null() || IsWindow(hwnd) == 0 {
                    return ("The application window no longer exists.".to_string(), true);
                }
                if IsIconic(hwnd) != 0 {
                    ShowWindow(hwnd, SW_RESTORE);
                } else {
                    ShowWindow(hwnd, SW_SHOW);
                }
                if SetForegroundWindow(hwnd) == 0 {
                    ("Windows did not allow switching to this window.".to_string(), true)
                } else {
                    ("Switched to the application window.".to_string(), false)
                }
            },
            Action::OpenLocation { path, label } => {
                let expanded = expand_env(&path);
                if expanded.is_empty() || !Path::new(&expanded).exists() {
                    return (
                        format!("Location not found for {}: {}", label, if path.is_empty() { "(none)" } else { &path }),
                        true,
                    );
                }
                let params = format!("/select,\"{expanded}\"");
                match shell_execute("open", "explorer.exe", Some(&params), SW_SHOWNORMAL) {
                    Ok(()) => (format!("Opened location for {label}."), false),
                    Err(e) => (e, true),
                }
            }
            Action::RunNewTask { command, admin } => {
                let command = command.trim();
                if command.is_empty() {
                    return ("Enter a command or program name.".to_string(), true);
                }
                let verb = if admin { "runas" } else { "open" };
                let params = format!("/C {command}");
                match shell_execute(verb, "cmd.exe", Some(&params), SW_SHOWNORMAL) {
                    Ok(()) => (
                        if admin {
                            format!("Started elevated task: {command}")
                        } else {
                            format!("Started task: {command}")
                        },
                        false,
                    ),
                    Err(e) => (
                        format!("Could not start task: {e}. Elevation may have been cancelled."),
                        true,
                    ),
                }
            }
            Action::ToggleStartup { id, enable } => {
                let Some((root_name, key, value_name)) = parse_startup_id(&id) else {
                    return ("Invalid startup item identifier.".to_string(), true);
                };
                let root = if root_name == "HKCU" {
                    HKEY_CURRENT_USER
                } else {
                    HKEY_LOCAL_MACHINE
                };
                let mut data = [0u8; 12];
                data[0] = if enable { 0x02 } else { 0x03 };
                match reg_write_binary(root, &key, &value_name, &data) {
                    Ok(()) => (
                        format!(
                            "Startup item '{}' {}.",
                            value_name,
                            if enable { "enabled" } else { "disabled" }
                        ),
                        false,
                    ),
                    Err(code) => (
                        format!(
                            "Could not change startup item '{value_name}': {}. {}",
                            win_err(code),
                            if root_name == "HKLM" {
                                "Run RustyFytmg as administrator for all-users items."
                            } else {
                                ""
                            }
                        )
                        .trim()
                        .to_string(),
                        true,
                    ),
                }
            }
            Action::ServiceAction { name, action } => {
                let result = run_service_action(&name, action);
                if !result.1 {
                    self.service_meta.remove(&name);
                }
                result
            }
            Action::SetServiceStartType { name, start_type } => {
                let result = change_service_start_type(&name, start_type);
                if !result.1 {
                    self.service_meta.remove(&name);
                }
                result
            }
            Action::SignOffSession { id, user } => unsafe {
                if WTSLogoffSession(WTS_CURRENT_SERVER_HANDLE, id, 0) != 0 {
                    (format!("Signing off {user} (session {id})."), false)
                } else {
                    (last_err(&format!("Could not sign off {user}")), true)
                }
            },
            Action::DisconnectSession { id, user } => unsafe {
                if WTSDisconnectSession(WTS_CURRENT_SERVER_HANDLE, id, 0) != 0 {
                    (format!("Disconnected {user} (session {id})."), false)
                } else {
                    (last_err(&format!("Could not disconnect {user}")), true)
                }
            },
            Action::OpenServicesConsole => match shell_execute("open", "services.msc", None, SW_SHOWNORMAL) {
                Ok(()) => ("Opened Services console.".to_string(), false),
                Err(e) => (e, true),
            },
            Action::ClearAppHistory => {
                self.history.clear();
                ("App history cleared.".to_string(), false)
            }
        }
    }
}
