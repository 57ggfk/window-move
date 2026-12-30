//! Persistent ledger of windows hidden by this manager, with identity checks.
#![forbid(unsafe_code)]

use crate::model::{Rect, Screen, WindowInfo, WindowState};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const MAX_HIDDEN_WINDOWS: usize = 64;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HiddenPlacement {
    pub flags: u32,
    pub min_position: (i32, i32),
    pub max_position: (i32, i32),
    pub normal: Rect,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HiddenWindow {
    pub hwnd: usize,
    pub pid: u32,
    pub title: String,
    pub program: String,
    pub screen_index: usize,
    pub monitor: usize,
    pub rect: Rect,
    pub placement: HiddenPlacement,
    pub state: WindowState,
    pub topmost: bool,
    pub hidden_at: u64,
    pub signature: String,
}

impl HiddenWindow {
    #[allow(clippy::too_many_arguments)]
    pub fn from_capture(
        hwnd: usize,
        pid: u32,
        title: String,
        program: String,
        screen_index: usize,
        monitor: usize,
        rect: Rect,
        placement: HiddenPlacement,
        state: WindowState,
        topmost: bool,
    ) -> Self {
        let hidden_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| duration.as_secs());
        let signature = identity_signature(hwnd, pid, &title, &program);
        Self {
            hwnd,
            pid,
            title,
            program,
            screen_index,
            monitor,
            rect,
            placement,
            state,
            topmost,
            hidden_at,
            signature,
        }
    }

    /// A persisted placement is only trusted if the live window still belongs
    /// to the same process and still carries the same title and program.
    pub fn verify_identity(&self, live: &WindowInfo) -> Result<(), IdentityError> {
        if self.hwnd != live.hwnd {
            return Err(IdentityError::Changed);
        }
        if self.pid != live.pid {
            return Err(IdentityError::ReusedHandle);
        }
        if self.title != live.title || self.program != live.program {
            return Err(IdentityError::Changed);
        }
        if !self.signature.is_empty()
            && self.signature != identity_signature(self.hwnd, self.pid, &self.title, &self.program)
        {
            return Err(IdentityError::Changed);
        }
        Ok(())
    }

    pub fn display_title(&self, privacy: crate::settings::PrivacyMode) -> String {
        match privacy {
            crate::settings::PrivacyMode::Normal => self.title.clone(),
            crate::settings::PrivacyMode::Glass | crate::settings::PrivacyMode::Hidden => {
                "••••".into()
            }
        }
    }

    fn encode(&self) -> String {
        format!(
            "hwnd={:#x}\tpid={}\ttitle={}\tprogram={}\tscreen={}\tmonitor={}\trect={},{},{},{}\tnormal={},{},{},{}\tflags={}\tmin={},{}\tmax={},{}\tstate={}\ttopmost={}\thidden_at={}\tsignature={}\n",
            self.hwnd,
            self.pid,
            escape(&self.title),
            escape(&self.program),
            self.screen_index,
            self.monitor,
            self.rect.left,
            self.rect.top,
            self.rect.right,
            self.rect.bottom,
            self.placement.normal.left,
            self.placement.normal.top,
            self.placement.normal.right,
            self.placement.normal.bottom,
            self.placement.flags,
            self.placement.min_position.0,
            self.placement.min_position.1,
            self.placement.max_position.0,
            self.placement.max_position.1,
            self.state.as_str(),
            self.topmost,
            self.hidden_at,
            self.signature,
        )
    }

    fn decode(line: &str) -> Option<Self> {
        let mut hwnd = None;
        let mut pid = None;
        let mut title = None;
        let mut program = None;
        let mut screen_index = None;
        let mut monitor = None;
        let mut rect = None;
        let mut normal = None;
        let mut flags = 0u32;
        let mut min_position = (0, 0);
        let mut max_position = (0, 0);
        let mut state = None;
        let mut topmost = None;
        let mut hidden_at = 0u64;
        let mut signature = String::new();
        for field in line.trim_end().split('\t') {
            let (key, value) = field.split_once('=')?;
            match key {
                "hwnd" => {
                    hwnd = Some(usize::from_str_radix(value.trim_start_matches("0x"), 16).ok()?)
                }
                "pid" => pid = Some(value.parse().ok()?),
                "title" => title = Some(unescape(value)?),
                "program" => program = Some(unescape(value)?),
                "screen" => screen_index = Some(value.parse().ok()?),
                "monitor" => monitor = Some(value.parse().ok()?),
                "rect" => rect = parse_rect(value),
                "normal" => normal = parse_rect(value),
                "flags" => flags = value.parse().ok()?,
                "min" => min_position = parse_point(value)?,
                "max" => max_position = parse_point(value)?,
                "state" => {
                    state = Some(match value {
                        "normal" => WindowState::Normal,
                        "minimized" => WindowState::Minimized,
                        "maximized" => WindowState::Maximized,
                        _ => return None,
                    });
                }
                "topmost" => topmost = Some(value == "true"),
                "hidden_at" => hidden_at = value.parse().ok()?,
                "signature" => signature = value.to_string(),
                _ => {}
            }
        }
        let rect = rect?;
        Some(Self {
            hwnd: hwnd?,
            pid: pid?,
            title: title?,
            program: program?,
            screen_index: screen_index?,
            monitor: monitor?,
            rect,
            placement: HiddenPlacement {
                flags,
                min_position,
                max_position,
                normal: normal.unwrap_or(rect),
            },
            state: state?,
            topmost: topmost?,
            hidden_at,
            signature,
        })
    }
}

fn identity_signature(hwnd: usize, pid: u32, title: &str, program: &str) -> String {
    let mut hash = 0xcbf29ce484222325u64;
    let mut feed = |bytes: &[u8]| {
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x100000001b3);
        }
        hash ^= 0xff;
        hash = hash.wrapping_mul(0x100000001b3);
    };
    feed(&hwnd.to_le_bytes());
    feed(&pid.to_le_bytes());
    feed(title.as_bytes());
    feed(program.as_bytes());
    format!("{hash:016x}")
}

fn parse_rect(value: &str) -> Option<Rect> {
    let parts: Vec<i32> = value
        .split(',')
        .map(|part| part.parse().ok())
        .collect::<Option<_>>()?;
    if parts.len() != 4 {
        return None;
    }
    Some(Rect {
        left: parts[0],
        top: parts[1],
        right: parts[2],
        bottom: parts[3],
    })
}

fn parse_point(value: &str) -> Option<(i32, i32)> {
    let (left, top) = value.split_once(',')?;
    Some((left.parse().ok()?, top.parse().ok()?))
}

fn escape(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('\t', "\\t")
        .replace('\n', "\\n")
}

fn unescape(value: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next()? {
            '\\' => out.push('\\'),
            't' => out.push('\t'),
            'n' => out.push('\n'),
            _ => return None,
        }
    }
    Some(out)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdentityError {
    ReusedHandle,
    Changed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RestoreFailure {
    Gone,
    Identity(IdentityError),
    Denied(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RestoreReport {
    pub restored: Vec<HiddenWindow>,
    pub failed: Vec<(HiddenWindow, RestoreFailure)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HiddenStore {
    entries: BTreeMap<usize, HiddenWindow>,
    clean_exit: bool,
}

impl HiddenStore {
    pub fn load() -> Self {
        Self::load_from(&path())
    }

    pub fn load_from(file: &Path) -> Self {
        let Ok(text) = std::fs::read_to_string(file) else {
            return Self::default();
        };
        let mut store = Self::default();
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("session=") {
                store.clean_exit = rest.trim() == "clean";
                continue;
            }
            if let Some(entry) = HiddenWindow::decode(line) {
                store.entries.insert(entry.hwnd, entry);
            }
        }
        store
    }

    pub fn save(&self) -> io::Result<()> {
        self.save_to(&path())
    }

    pub fn save_to(&self, file: &Path) -> io::Result<()> {
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut text = format!(
            "session={}\n",
            if self.clean_exit { "clean" } else { "active" }
        );
        for entry in self.entries.values() {
            text.push_str(&entry.encode());
        }
        let temp = file.with_extension("txt.tmp");
        if let Err(error) = std::fs::write(&temp, text) {
            let _ = std::fs::remove_file(&temp);
            return Err(error);
        }
        if let Err(error) = std::fs::rename(&temp, file) {
            let _ = std::fs::remove_file(&temp);
            return Err(error);
        }
        Ok(())
    }

    /// Start a session and report whether the previous process ended while
    /// still owning hidden windows. The active marker is persisted before any
    /// new window is hidden.
    pub fn begin_session(&mut self) -> bool {
        let crashed = self.crashed_with_hidden_windows();
        self.clean_exit = false;
        let _ = self.save();
        crashed
    }

    pub fn mark_active(&mut self) {
        self.clean_exit = false;
        let _ = self.save();
    }

    pub fn mark_clean(&mut self) {
        self.clean_exit = true;
        let _ = self.save();
    }

    pub fn crashed_with_hidden_windows(&self) -> bool {
        !self.clean_exit && !self.entries.is_empty()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn contains(&self, hwnd: usize) -> bool {
        self.entries.contains_key(&hwnd)
    }

    pub fn get(&self, hwnd: usize) -> Option<&HiddenWindow> {
        self.entries.get(&hwnd)
    }

    pub fn list(&self) -> Vec<HiddenWindow> {
        self.entries.values().cloned().collect()
    }

    pub fn insert(&mut self, entry: HiddenWindow) -> Result<(), InsertError> {
        if self.entries.contains_key(&entry.hwnd) {
            return Err(InsertError::AlreadyHidden);
        }
        if self.entries.len() >= MAX_HIDDEN_WINDOWS {
            return Err(InsertError::Full);
        }
        self.entries.insert(entry.hwnd, entry);
        self.clean_exit = false;
        Ok(())
    }

    pub fn remove(&mut self, hwnd: usize) -> Option<HiddenWindow> {
        self.entries.remove(&hwnd)
    }

    pub fn record_outcome(&mut self, report: &RestoreReport) {
        for entry in &report.restored {
            self.entries.remove(&entry.hwnd);
        }
        // Failed records stay in the ledger so they remain auditable and
        // recoverable. A reused handle is quarantined rather than overwritten.
    }

    /// Resolve a saved placement against the current screens. When the
    /// original monitor is gone, center within the primary visible work area.
    pub fn fallback_rect(entry: &HiddenWindow, screens: &[Screen]) -> Option<(Rect, usize, bool)> {
        let Some(index) = screens
            .iter()
            .position(|screen| screen.monitor == entry.monitor)
        else {
            let index = screens
                .iter()
                .position(|screen| screen.primary)
                .or_else(|| {
                    screens
                        .iter()
                        .position(|screen| screen.rect.valid_restore_bounds())
                })?;
            let screen = &screens[index];
            let work = screen.work_rect.unwrap_or(screen.rect);
            let rect = center_rect(entry_base_rect(entry), work);
            return Some((rect, index, true));
        };
        let screen = &screens[index];
        let work = screen.work_rect.unwrap_or(screen.rect);
        if !entry.rect.valid_restore_bounds() {
            return Some((center_rect(entry_base_rect(entry), work), index, true));
        }
        if entry.rect.intersects(&work) {
            Some((entry.rect, index, false))
        } else {
            Some((clamp_to_work(entry.rect, work), index, true))
        }
    }

    pub fn restore_rect(
        entry: &HiddenWindow,
        screens: &[Screen],
        target_screen: Option<usize>,
    ) -> Option<(Rect, usize, bool)> {
        if let Some(index) = target_screen {
            let screen = screens.get(index)?;
            let work = screen.work_rect.unwrap_or(screen.rect);
            return Some((center_rect(entry_base_rect(entry), work), index, false));
        }
        Self::fallback_rect(entry, screens)
    }
}

fn entry_base_rect(entry: &HiddenWindow) -> Rect {
    if entry.placement.normal.valid_restore_bounds() {
        entry.placement.normal
    } else {
        entry.rect
    }
}

fn center_rect(rect: Rect, work: Rect) -> Rect {
    let width = rect.width().min(work.width()).max(1);
    let height = rect.height().min(work.height()).max(1);
    let left = work.left + (work.width() - width) / 2;
    let top = work.top + (work.height() - height) / 2;
    Rect {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

pub fn clamp_to_work(rect: Rect, work: Rect) -> Rect {
    let width = rect.width().min(work.width()).max(1);
    let height = rect.height().min(work.height()).max(1);
    let left = rect
        .left
        .clamp(work.left, (work.right - width).max(work.left));
    let top = rect
        .top
        .clamp(work.top, (work.bottom - height).max(work.top));
    Rect {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

pub fn path() -> PathBuf {
    crate::settings::path()
        .parent()
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("hidden_windows.txt")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InsertError {
    AlreadyHidden,
    Full,
}

impl std::fmt::Display for InsertError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AlreadyHidden => formatter.write_str("window is already recorded as hidden"),
            Self::Full => formatter.write_str("hidden window ledger is full"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn entry(hwnd: usize) -> HiddenWindow {
        HiddenWindow::from_capture(
            hwnd,
            100,
            "Secret\t\\Doc".into(),
            "notepad.exe".into(),
            0,
            1,
            Rect {
                left: 10,
                top: 20,
                right: 310,
                bottom: 220,
            },
            HiddenPlacement {
                flags: 2,
                min_position: (-32000, -32000),
                max_position: (-32000, -32000),
                normal: Rect {
                    left: 10,
                    top: 20,
                    right: 310,
                    bottom: 220,
                },
            },
            WindowState::Maximized,
            true,
        )
    }

    fn screen(monitor: usize, primary: bool) -> Screen {
        Screen {
            monitor,
            rect: Rect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080,
            },
            work_rect: Some(Rect {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1040,
            }),
            primary,
            dpi: 96,
        }
    }

    fn info(hwnd: usize, pid: u32) -> WindowInfo {
        WindowInfo {
            hwnd,
            pid,
            title: "Secret\t\\Doc".into(),
            program: "notepad.exe".into(),
            screen: 0,
            rect: Rect::default(),
            state: WindowState::Normal,
            topmost: false,
        }
    }

    fn temp_file(name: &str) -> PathBuf {
        let root = std::env::current_dir()
            .unwrap()
            .join("target")
            .join(format!(
                "hidden-unit-{}-{}-{}",
                std::process::id(),
                name,
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
        std::fs::create_dir_all(&root).unwrap();
        root.join("hidden_windows.txt")
    }

    #[test]
    fn ledger_round_trips_escaped_titles_placement_and_session_state() {
        let file = temp_file("roundtrip");
        let mut store = HiddenStore::default();
        store.insert(entry(0x1234)).unwrap();
        store.save_to(&file).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("session=active\n"));
        assert!(text.contains("normal=10,20,310,220"));
        assert!(text.contains("flags=2"));
        assert!(text.contains("hidden_at="));
        assert!(text.contains("signature="));
        assert_eq!(HiddenStore::load_from(&file), store);
        store.clean_exit = true;
        store.save_to(&file).unwrap();
        let loaded = HiddenStore::load_from(&file);
        assert_eq!(loaded.len(), 1);
        assert!(!loaded.crashed_with_hidden_windows());
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }

    #[test]
    fn begin_session_keeps_reporting_unclean_session_until_resolved() {
        let file = temp_file("crash");
        let mut crashed = HiddenStore::default();
        crashed.insert(entry(1)).unwrap();
        crashed.clean_exit = false;
        crashed.save_to(&file).unwrap();
        let mut reopened = HiddenStore::load_from(&file);
        assert!(reopened.begin_session());
        let mut reopened = HiddenStore::load_from(&file);
        assert!(reopened.begin_session());
        let mut clean = HiddenStore::default();
        clean.clean_exit = true;
        clean.save_to(&file).unwrap();
        let mut reopened = HiddenStore::load_from(&file);
        assert!(!reopened.begin_session());
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }

    #[test]
    fn identity_checks_reject_reused_handles_changed_titles_and_tampering() {
        let saved = entry(7);
        assert_eq!(saved.verify_identity(&info(7, 100)), Ok(()));
        assert_eq!(
            saved.verify_identity(&info(7, 200)),
            Err(IdentityError::ReusedHandle)
        );
        let mut changed = info(7, 100);
        changed.title = "Renamed".into();
        assert_eq!(saved.verify_identity(&changed), Err(IdentityError::Changed));
        let mut program = info(7, 100);
        program.program = "other.exe".into();
        assert_eq!(saved.verify_identity(&program), Err(IdentityError::Changed));
        let mut tampered = saved.clone();
        tampered.signature = "0000000000000000".into();
        assert_eq!(
            tampered.verify_identity(&info(7, 100)),
            Err(IdentityError::Changed)
        );
    }

    #[test]
    fn restore_report_only_removes_successful_entries() {
        let mut store = HiddenStore::default();
        store.insert(entry(1)).unwrap();
        store.insert(entry(2)).unwrap();
        let report = RestoreReport {
            restored: vec![entry(1)],
            failed: vec![(
                entry(2),
                RestoreFailure::Identity(IdentityError::ReusedHandle),
            )],
        };
        assert!(!report.restored.is_empty() && !report.failed.is_empty());
        store.record_outcome(&report);
        assert_eq!(store.len(), 1);
        assert!(store.contains(2));
    }

    #[test]
    fn disconnected_original_screen_falls_back_to_visible_work_area() {
        let saved = entry(1);
        let screens = [screen(9, true)];
        let (rect, index, fallback) = HiddenStore::fallback_rect(&saved, &screens).unwrap();
        assert!(fallback);
        assert_eq!(index, 0);
        assert_eq!(
            rect,
            Rect {
                left: 810,
                top: 420,
                right: 1110,
                bottom: 620
            }
        );
        let screens = [screen(1, false), screen(9, true)];
        let (rect, index, fallback) = HiddenStore::fallback_rect(&saved, &screens).unwrap();
        assert!(!fallback);
        assert_eq!(index, 0);
        assert_eq!(rect, saved.rect);
        let (rect, index, fallback) = HiddenStore::restore_rect(&saved, &screens, Some(1)).unwrap();
        assert!(!fallback);
        assert_eq!(index, 1);
        assert_eq!(rect.width(), 300);
        assert_eq!(rect.height(), 200);
    }

    #[test]
    fn privacy_mode_masks_hidden_titles() {
        let saved = entry(1);
        assert_eq!(
            saved.display_title(crate::settings::PrivacyMode::Normal),
            "Secret\t\\Doc"
        );
        for mode in [
            crate::settings::PrivacyMode::Glass,
            crate::settings::PrivacyMode::Hidden,
        ] {
            assert_eq!(saved.display_title(mode), "••••");
        }
    }
}
