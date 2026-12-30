//! Persistent ledger of windows hidden by this manager, with identity checks.
#![forbid(unsafe_code)]

use crate::model::{Rect, Screen, WindowInfo, WindowState, WindowTarget};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub const MAX_HIDDEN_WINDOWS: usize = 64;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HiddenPlacement {
    pub flags: u32,
    pub min_position: (i32, i32),
    pub max_position: (i32, i32),
    pub normal: Rect,
}

// Wall-clock seconds and the identity signature can both repeat on a rapid re-hide.
// Only in-process notifications carry this key. Loading a ledger starts fresh.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HiddenId {
    pub hwnd: usize,
    generation: u64,
}

fn next_generation() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visibility {
    Hidden,
    Visible,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HiddenWindow {
    generation: u64,
    pub failure: Option<RestoreFailure>,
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
    pub fn id(&self) -> HiddenId {
        HiddenId {
            hwnd: self.hwnd,
            generation: self.generation,
        }
    }

    pub fn pending(&self) -> bool {
        !matches!(
            self.failure,
            Some(RestoreFailure::Gone | RestoreFailure::Identity(_))
        )
    }

    pub fn active(&self) -> bool {
        self.failure.is_none()
    }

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
            generation: next_generation(),
            failure: None,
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
        let status = match self.failure {
            Some(RestoreFailure::Unreadable) => "\tretry=unreadable",
            Some(RestoreFailure::Gone) => "\tconflict=gone",
            Some(RestoreFailure::Identity(IdentityError::ReusedHandle)) => "\tconflict=reused",
            Some(RestoreFailure::Identity(IdentityError::Changed)) => "\tconflict=changed",
            _ => "",
        };
        format!(
            "hwnd={:#x}\tpid={}\ttitle={}\tprogram={}\tscreen={}\tmonitor={}\trect={},{},{},{}\tnormal={},{},{},{}\tflags={}\tmin={},{}\tmax={},{}\tstate={}\ttopmost={}\thidden_at={}\tsignature={}{status}\n",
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
        let mut failure = None;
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
                "retry" if value == "unreadable" && failure.is_none() => {
                    failure = Some(RestoreFailure::Unreadable)
                }
                "conflict" => {
                    failure = Some(match value {
                        "gone" => RestoreFailure::Gone,
                        "reused" => RestoreFailure::Identity(IdentityError::ReusedHandle),
                        _ => RestoreFailure::Identity(IdentityError::Changed),
                    })
                }
                _ => {}
            }
        }
        let rect = rect?;
        Some(Self {
            generation: next_generation(),
            failure,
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
    Unreadable,
    Identity(IdentityError),
    Denied(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RestoreReport {
    pub restored: Vec<HiddenWindow>,
    pub already_visible: Vec<HiddenId>,
    pub failed: Vec<(HiddenWindow, RestoreFailure)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HiddenStore {
    entries: BTreeMap<usize, HiddenWindow>,
    clean_exit: bool,
}

impl HiddenStore {
    pub fn load() -> io::Result<Self> {
        Self::load_from(&path())
    }

    pub fn load_from(file: &Path) -> io::Result<Self> {
        let text = match std::fs::read_to_string(file) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(error) => return Err(error),
        };
        let mut store = Self::default();
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("session=") {
                store.clean_exit = rest.trim() == "clean";
                continue;
            }
            if line.trim().is_empty() {
                continue;
            }
            let entry = HiddenWindow::decode(line).ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "invalid hidden window record")
            })?;
            if store.entries.insert(entry.hwnd, entry).is_some() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "duplicate hidden window record",
                ));
            }
        }
        Ok(store)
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

    pub fn begin_session(&mut self) -> bool {
        let crashed = self.crashed_with_hidden_windows();
        self.clean_exit = false;
        crashed
    }

    pub fn finish_session(&mut self) {
        self.clean_exit = !self.entries.values().any(HiddenWindow::pending);
    }

    pub fn crashed_with_hidden_windows(&self) -> bool {
        !self.clean_exit && self.active_count() > 0
    }

    pub fn pending(&self) -> impl Iterator<Item = &HiddenWindow> {
        self.entries.values().filter(|entry| entry.pending())
    }

    pub fn active_count(&self) -> usize {
        self.entries.values().filter(|entry| entry.active()).count()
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
        self.entries
            .values()
            .filter(|entry| entry.active())
            .cloned()
            .collect()
    }

    /// Only a verified, still-hidden record makes a duplicate request a no-op.
    pub fn already_hidden(&self, target: WindowTarget) -> Result<bool, RestoreFailure> {
        let Some(entry) = self.get(target.hwnd) else {
            return Ok(false);
        };
        if let Some(failure) = &entry.failure {
            return Err(failure.clone());
        }
        if entry.pid != target.pid {
            return Err(RestoreFailure::Identity(IdentityError::ReusedHandle));
        }
        Ok(true)
    }

    pub fn check_insert(&self, hwnd: usize) -> Result<(), InsertError> {
        if self.contains(hwnd) {
            return Err(InsertError::AlreadyHidden);
        }
        if self.pending().count() >= MAX_HIDDEN_WINDOWS {
            return Err(InsertError::Full);
        }
        Ok(())
    }

    pub fn insert(&mut self, entry: HiddenWindow) -> Result<(), InsertError> {
        self.check_insert(entry.hwnd)?;
        self.entries.insert(entry.hwnd, entry);
        self.clean_exit = false;
        Ok(())
    }

    pub fn remove(&mut self, hwnd: usize) -> Option<HiddenWindow> {
        self.entries.remove(&hwnd)
    }

    pub fn current(&self, id: HiddenId) -> Option<&HiddenWindow> {
        self.get(id.hwnd)
            .filter(|entry| entry.id() == id && entry.pending())
    }

    /// Apply only to the observed generation. Keep doubtful identities as evidence.
    pub fn observe(&mut self, id: HiddenId, result: Result<Visibility, RestoreFailure>) -> bool {
        let Some(entry) = self.entries.get_mut(&id.hwnd) else {
            return false;
        };
        if entry.id() != id || !entry.pending() {
            return false;
        }
        let failure = match result {
            Ok(Visibility::Visible) => {
                self.entries.remove(&id.hwnd);
                return true;
            }
            Ok(Visibility::Hidden) => None,
            Err(RestoreFailure::Denied(_)) => return false,
            Err(failure) => Some(failure),
        };
        if entry.failure == failure {
            return false;
        }
        entry.failure = failure;
        true
    }

    pub fn record_outcome(&mut self, report: &RestoreReport) {
        for entry in &report.restored {
            self.observe(entry.id(), Ok(Visibility::Visible));
        }
        for &id in &report.already_visible {
            self.observe(id, Ok(Visibility::Visible));
        }
        for (entry, failure) in &report.failed {
            self.observe(entry.id(), Err(failure.clone()));
        }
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
        let loaded = HiddenStore::load_from(&file).unwrap();
        assert_ne!(
            loaded.get(0x1234).unwrap().id(),
            store.get(0x1234).unwrap().id()
        );
        assert_eq!(
            loaded.get(0x1234).unwrap().encode(),
            store.get(0x1234).unwrap().encode()
        );
        store.clean_exit = true;
        store.save_to(&file).unwrap();
        let loaded = HiddenStore::load_from(&file).unwrap();
        assert_eq!(loaded.active_count(), 1);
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
        let mut reopened = HiddenStore::load_from(&file).unwrap();
        assert!(reopened.begin_session());
        reopened.save_to(&file).unwrap();
        let mut reopened = HiddenStore::load_from(&file).unwrap();
        assert!(reopened.begin_session());
        let mut clean = HiddenStore::default();
        clean.clean_exit = true;
        clean.save_to(&file).unwrap();
        let mut reopened = HiddenStore::load_from(&file).unwrap();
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
            restored: vec![store.get(1).unwrap().clone()],
            already_visible: Vec::new(),
            failed: vec![(
                store.get(2).unwrap().clone(),
                RestoreFailure::Identity(IdentityError::ReusedHandle),
            )],
        };
        assert!(!report.restored.is_empty() && !report.failed.is_empty());
        store.record_outcome(&report);
        assert!(!store.contains(1));
        assert_eq!(store.active_count(), 0);
        assert!(store.contains(2));
    }

    #[test]
    fn repeat_hide_and_exit_use_only_the_current_verified_generation() {
        let mut store = HiddenStore::default();
        let target = info(7, 100).target();
        let first = entry(7);
        assert_eq!(store.already_hidden(target), Ok(false));
        store.insert(first.clone()).unwrap();
        assert_eq!(store.already_hidden(target), Ok(true));
        assert_eq!(
            store.already_hidden(info(7, 101).target()),
            Err(RestoreFailure::Identity(IdentityError::ReusedHandle))
        );
        assert_eq!(store.get(7).unwrap().id(), first.id());
        store.insert(entry(8)).unwrap();
        assert!(store.observe(first.id(), Ok(Visibility::Visible)));
        assert_eq!(store.already_hidden(target), Ok(false));
        assert_eq!(
            store
                .list()
                .iter()
                .map(|item| item.hwnd)
                .collect::<Vec<_>>(),
            [8]
        );
        let new = entry(7);
        store.insert(new.clone()).unwrap();
        assert!(!store.observe(first.id(), Ok(Visibility::Visible)));
        assert_eq!(store.get(7).unwrap().id(), new.id());
        assert!(store.observe(new.id(), Err(RestoreFailure::Unreadable)));
        assert_eq!(
            store.already_hidden(target),
            Err(RestoreFailure::Unreadable)
        );
    }

    #[test]
    fn incomplete_or_duplicate_records_are_not_loaded_as_an_empty_or_partial_ledger() {
        let file = temp_file("invalid");
        let line = entry(1).encode();
        for suffix in ["hwnd=0x2\n", line.as_str()] {
            let contents = format!("session=active\n{line}{suffix}");
            std::fs::write(&file, &contents).unwrap();
            assert_eq!(
                HiddenStore::load_from(&file).unwrap_err().kind(),
                io::ErrorKind::InvalidData
            );
            assert_eq!(std::fs::read_to_string(&file).unwrap(), contents);
        }
        std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }

    #[test]
    fn failed_reconciliation_write_preserves_the_previous_file_until_retry() {
        let file = temp_file("save-retry");
        let mut store = HiddenStore::default();
        let saved = entry(1);
        store.insert(saved.clone()).unwrap();
        store.save_to(&file).unwrap();
        let block = file.with_extension("txt.tmp");
        std::fs::create_dir(&block).unwrap();
        assert!(store.observe(saved.id(), Ok(Visibility::Visible)));
        assert!(store.save_to(&file).is_err());
        assert!(HiddenStore::load_from(&file)
            .unwrap()
            .crashed_with_hidden_windows());
        std::fs::remove_dir(&block).unwrap();
        store.save_to(&file).unwrap();
        assert!(!HiddenStore::load_from(&file)
            .unwrap()
            .crashed_with_hidden_windows());
        std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }

    #[test]
    fn conflicts_survive_reload_but_do_not_trigger_recovery_or_consume_capacity() {
        let file = temp_file("conflicts");
        let mut store = HiddenStore::default();
        let mut renamed = info(3, 100);
        renamed.title.push('!');
        let reasons = [
            RestoreFailure::Gone,
            RestoreFailure::Identity(entry(2).verify_identity(&info(2, 101)).unwrap_err()),
            RestoreFailure::Identity(entry(3).verify_identity(&renamed).unwrap_err()),
        ];
        for (index, reason) in reasons.iter().enumerate() {
            let saved = entry(index + 1);
            store.insert(saved.clone()).unwrap();
            assert!(store.observe(saved.id(), Err(reason.clone())));
            assert!(!store.observe(saved.id(), Ok(Visibility::Visible)));
        }
        store.save_to(&file).unwrap();
        let mut loaded = HiddenStore::load_from(&file).unwrap();
        assert!(!loaded.begin_session());
        assert!(loaded.list().is_empty());
        for (index, reason) in reasons.iter().enumerate() {
            assert_eq!(
                loaded.get(index + 1).unwrap().failure.as_ref(),
                Some(reason)
            );
            assert_eq!(
                loaded.insert(entry(index + 1)),
                Err(InsertError::AlreadyHidden)
            );
        }
        for i in 0..MAX_HIDDEN_WINDOWS {
            loaded.insert(entry(100 + i)).unwrap();
        }
        assert_eq!(loaded.check_insert(999), Err(InsertError::Full));
        std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }

    #[test]
    fn unreadable_and_denied_are_retryable_and_only_verified_windows_count() {
        let mut store = HiddenStore::default();
        let saved = entry(7);
        store.insert(saved.clone()).unwrap();
        assert!(store.observe(saved.id(), Err(RestoreFailure::Unreadable)));
        assert!(store.list().is_empty());
        assert!(store.pending().next().is_some());
        store.finish_session();
        assert!(!store.clean_exit);
        assert!(store.observe(saved.id(), Ok(Visibility::Hidden)));
        assert!(!store.observe(saved.id(), Err(RestoreFailure::Denied("blocked".into()))));
        assert!(store.crashed_with_hidden_windows());
        assert_eq!(store.list(), [saved.clone()]);
        assert!(store.observe(saved.id(), Ok(Visibility::Visible)));
        store.finish_session();
        assert!(store.clean_exit && store.is_empty());
    }

    #[test]
    fn late_restore_report_cannot_remove_a_new_hide_for_the_same_window() {
        let mut store = HiddenStore::default();
        let old = entry(1);
        store.insert(old.clone()).unwrap();
        store.remove(1);
        let mut new = entry(1);
        new.hidden_at = old.hidden_at;
        store.insert(new.clone()).unwrap();
        store.record_outcome(&RestoreReport {
            restored: vec![old.clone()],
            already_visible: vec![old.id()],
            failed: vec![(old, RestoreFailure::Gone)],
        });
        assert_eq!(store.get(1), Some(&new));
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
