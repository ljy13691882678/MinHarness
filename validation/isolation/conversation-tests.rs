#![allow(dead_code, unused_imports)]
extern crate self as mh_android; extern crate self as mh_model; extern crate self as mh_policy;
mod types {
use crate::som::SomMark;
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "snake_case")]
pub enum DisplayTarget {
    #[default]
    Main,
    Virtual(u32),
}

#[derive(Debug, Clone)]
pub enum VDisplayFrameResult {
    Frame {
        bytes: Vec<u8>,
        mime: String,
        frame_seq: u64,
        display_id: u32,
        width: u32,
        height: u32,
    },
    Unchanged {
        frame_seq: u64,
        display_id: u32,
        width: u32,
        height: u32,
    },
    WaitingFrame {
        display_id: u32,
        width: u32,
        height: u32,
    },
    Inactive,
}

impl DisplayTarget {
    pub fn display_id(self) -> u32 {
        match self {
            Self::Main => 0,
            Self::Virtual(id) => id,
        }
    }

    pub fn is_virtual(self) -> bool {
        matches!(self, Self::Virtual(id) if id > 0)
    }

    pub fn from_display_id(display_id: u32) -> Self {
        if display_id > 0 {
            Self::Virtual(display_id)
        } else {
            Self::Main
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct ScreenSize {
    pub width: u32,
    pub height: u32,
}

impl Default for ScreenSize {
    fn default() -> Self {
        Self {
            width: 1080,
            height: 2400,
        }
    }
}

impl ScreenSize {
    /// Return effective oriented dimensions given Android Surface rotation (0, 1, 2, 3).
    pub fn oriented(self, rotation: u8) -> Self {
        let is_landscape = matches!(rotation % 4, 1 | 3);
        if is_landscape && self.width < self.height {
            Self {
                width: self.height,
                height: self.width,
            }
        } else if !is_landscape && self.width > self.height {
            // Preserve native landscape panels (tablets) unless explicitly rotated; only swap when
            // rotation is 1/3 and raw size was portrait.
            self
        } else {
            self
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Bounds {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Bounds {
    pub fn width(&self) -> i32 {
        (self.right - self.left).max(0)
    }

    pub fn height(&self) -> i32 {
        (self.bottom - self.top).max(0)
    }

    pub fn is_valid(&self) -> bool {
        self.right > self.left && self.bottom > self.top
    }

    pub fn center(&self) -> (i32, i32) {
        ((self.left + self.right) / 2, (self.top + self.bottom) / 2)
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x <= self.right && y >= self.top && y <= self.bottom
    }

    pub fn to_normalized(&self, screen: ScreenSize) -> [u16; 4] {
        let w = screen.width.max(1) as f64;
        let h = screen.height.max(1) as f64;
        let norm = |val: i32, max_dim: f64| -> u16 {
            ((val as f64 / max_dim) * 1000.0).round().clamp(0.0, 1000.0) as u16
        };
        [
            norm(self.left, w),
            norm(self.top, h),
            norm(self.right, w),
            norm(self.bottom, h),
        ]
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UiNode {
    pub id: u32,
    pub class_short: String,
    pub text: String,
    pub content_desc: String,
    pub resource_id: String,
    pub bounds: Bounds,
    pub norm_bounds: [u16; 4],
    pub clickable: bool,
    pub long_clickable: bool,
    pub scrollable: bool,
    pub checkable: bool,
    pub checked: bool,
    pub editable: bool,
    pub focused: bool,
    pub password: bool,
    pub enabled: bool,
}

impl UiNode {
    pub fn display_label(&self) -> String {
        if self.password {
            return "***(password)***".to_string();
        }
        match (!self.text.is_empty(), !self.content_desc.is_empty()) {
            (true, true) if self.text != self.content_desc => {
                format!("{} | {}", self.text, self.content_desc)
            }
            (true, _) => self.text.clone(),
            (false, true) => self.content_desc.clone(),
            (false, false) => String::new(),
        }
    }

    pub fn norm_center(&self) -> (u16, u16) {
        let [x1, y1, x2, y2] = self.norm_bounds;
        (((x1 as u32 + x2 as u32) / 2) as u16, ((y1 as u32 + y2 as u32) / 2) as u16)
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiSnapshot {
    pub foreground_package: String,
    pub foreground_activity: String,
    pub screen: ScreenSize,
    #[serde(default)]
    pub display_id: u32,
    #[serde(default)]
    pub rotation: u8,
    #[serde(default = "default_true")]
    pub screen_on: bool,
    #[serde(default)]
    pub screen_locked: bool,
    pub keyboard_visible: bool,
    pub nodes: Vec<UiNode>,
    pub state_hash: String,
    pub capture_ms: u64,
    #[serde(skip)]
    pub screenshot_png: Option<Vec<u8>>,
    /// MIME type of `screenshot_png` (defaults to `"image/png"`, bridge may return `"image/jpeg"`).
    #[serde(skip)]
    pub screenshot_mime: Option<String>,
    #[serde(default)]
    pub som_annotated: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub som_marks: Vec<SomMark>,
}

impl UiSnapshot {
    pub fn empty_unavailable(reason: &str) -> Self {
        Self {
            foreground_package: "unavailable".to_string(),
            foreground_activity: reason.to_string(),
            screen: ScreenSize::default(),
            display_id: 0,
            rotation: 0,
            screen_on: false,
            screen_locked: true,
            keyboard_visible: false,
            nodes: Vec::new(),
            state_hash: "unavailable".to_string(),
            capture_ms: 0,
            screenshot_png: None,
            screenshot_mime: None,
            som_annotated: false,
            som_marks: Vec::new(),
        }
    }

    pub fn empty_unobserved() -> Self {
        Self {
            foreground_package: "unobserved".to_string(),
            foreground_activity: String::new(),
            screen: ScreenSize::default(),
            display_id: 0,
            rotation: 0,
            screen_on: true,
            screen_locked: false,
            keyboard_visible: false,
            nodes: Vec::new(),
            state_hash: "unobserved".to_string(),
            capture_ms: 0,
            screenshot_png: None,
            screenshot_mime: None,
            som_annotated: false,
            som_marks: Vec::new(),
        }
    }

    pub fn privacy_blocked(package: &str) -> Self {
        Self {
            foreground_package: package.to_string(),
            foreground_activity: "[PRIVACY_BLOCKED]".to_string(),
            screen: ScreenSize::default(),
            display_id: 0,
            rotation: 0,
            screen_on: true,
            screen_locked: false,
            keyboard_visible: false,
            nodes: Vec::new(),
            state_hash: format!("privacy_blocked:{}", package),
            capture_ms: 0,
            screenshot_png: None,
            screenshot_mime: None,
            som_annotated: false,
            som_marks: Vec::new(),
        }
    }

    pub fn is_privacy_blocked(&self) -> bool {
        self.state_hash.starts_with("privacy_blocked:")
    }

    pub fn screenshot_mime_type(&self) -> &str {
        self.screenshot_mime.as_deref().unwrap_or("image/png")
    }

    pub fn find_node(&self, id: u32) -> Option<&UiNode> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn find_node_at_norm(&self, x: u16, y: u16) -> Option<&UiNode> {
        let px = ((x as f64 / 1000.0) * self.screen.width as f64).round() as i32;
        let py = ((y as f64 / 1000.0) * self.screen.height as f64).round() as i32;
        // Prefer smallest bounding box containing (px, py)
        self.nodes
            .iter()
            .filter(|n| n.bounds.contains(px, py))
            .min_by_key(|n| (n.bounds.width() as i64) * (n.bounds.height() as i64))
    }

    pub fn norm_to_pixel(&self, x: u16, y: u16) -> (i32, i32) {
        let px = ((x.min(1000) as f64 / 1000.0) * self.screen.width as f64).round() as i32;
        let py = ((y.min(1000) as f64 / 1000.0) * self.screen.height as f64).round() as i32;
        (px, py)
    }

    /// Compact single-line summary used during context compaction of historical turns.
    pub fn to_compact_summary(&self) -> String {
        let labels: Vec<String> = self
            .nodes
            .iter()
            .filter_map(|n| {
                let l = n.display_label();
                if l.is_empty() {
                    None
                } else {
                    Some(truncate_str(&l.replace('\n', " "), 24))
                }
            })
            .take(8)
            .collect();
        let disp_tag = if self.display_id > 0 {
            format!(" [VirtualDisplay #{}]", self.display_id)
        } else {
            String::new()
        };
        format!(
            "[CompactScreen]{} App: {}/{} | {} nodes | Key text: {}",
            disp_tag,
            self.foreground_package,
            self.foreground_activity,
            self.nodes.len(),
            labels.join(" · ")
        )
    }

    /// Render a token-efficient structured text representation optimized for LLM reasoning.
    pub fn to_llm_text(&self) -> String {
        if self.state_hash.starts_with("privacy_blocked:") {
            return format!(
                "[Privacy Guard Active] App '{}' is in `privacy_blocked_packages`. Screen UI hierarchy and screenshots are blocked from leaving this device. Ask the user directly or switch away from this protected app.",
                self.foreground_package
            );
        }
        let mut out = String::with_capacity(self.nodes.len() * 72 + 200);
        let ime = if self.keyboard_visible {
            "visible"
        } else {
            "hidden"
        };
        let orient = if self.screen.width > self.screen.height {
            "landscape"
        } else {
            "portrait"
        };
        let disp_note = if self.display_id > 0 {
            format!(" | VirtualDisplay #{}", self.display_id)
        } else {
            String::new()
        };
        let lock_note = if !self.screen_on {
            " | SCREEN_OFF"
        } else if self.screen_locked {
            " | LOCKED"
        } else {
            ""
        };
        let _ = writeln!(
            out,
            "[Screen] {}x{} ({}){} | App: {}/{} | IME: {}{} | Hash: {}",
            self.screen.width,
            self.screen.height,
            orient,
            disp_note,
            self.foreground_package,
            self.foreground_activity,
            ime,
            lock_note,
            &self.state_hash[..self.state_hash.len().min(12)]
        );
        let _ = writeln!(
            out,
            "[Elements] ({} nodes, coords normalized 0..1000)",
            self.nodes.len()
        );

        for n in &self.nodes {
            let mut flags = Vec::with_capacity(6);
            if n.clickable {
                flags.push("click");
            }
            if n.long_clickable {
                flags.push("long");
            }
            if n.editable {
                flags.push("edit");
            }
            if n.scrollable {
                flags.push("scroll");
            }
            if n.checkable {
                flags.push(if n.checked { "checked" } else { "unchecked" });
            }
            if n.focused {
                flags.push("focused");
            }
            if n.password {
                flags.push("password");
            }
            if !n.enabled {
                flags.push("disabled");
            }

            let label = n.display_label();
            let _ = write!(out, "[{}] {}", n.id, n.class_short);
            if !label.is_empty() {
                let compact = truncate_str(&label.replace('\n', " "), 80);
                let _ = write!(out, " \"{}\"", compact);
            }
            if !n.resource_id.is_empty() {
                let _ = write!(out, " id={}", n.resource_id);
            }
            let [x1, y1, x2, y2] = n.norm_bounds;
            let _ = write!(out, " ({},{},{},{})", x1, y1, x2, y2);
            if !flags.is_empty() {
                let _ = write!(out, " [{}]", flags.join(","));
            }
            out.push('\n');
        }
        out
    }
}

fn truncate_str(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        t.push('…');
        t
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub model: String,
    pub android_version: String,
    pub sdk_int: u32,
    pub abi: String,
    pub screen: ScreenSize,
    pub is_root_available: bool,
    pub transport: String,
    #[serde(default)]
    pub dex_bridge_active: bool,
    #[serde(default)]
    pub active_display_id: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AndroidKey {
    Back,
    Home,
    Enter,
    Recents,
    Delete,
    Tab,
    Power,
    VolumeUp,
    VolumeDown,
}

impl AndroidKey {
    pub fn keycode(&self) -> &'static str {
        match self {
            AndroidKey::Back => "KEYCODE_BACK",
            AndroidKey::Home => "KEYCODE_HOME",
            AndroidKey::Enter => "KEYCODE_ENTER",
            AndroidKey::Recents => "KEYCODE_APP_SWITCH",
            AndroidKey::Delete => "KEYCODE_DEL",
            AndroidKey::Tab => "KEYCODE_TAB",
            AndroidKey::Power => "KEYCODE_POWER",
            AndroidKey::VolumeUp => "KEYCODE_VOLUME_UP",
            AndroidKey::VolumeDown => "KEYCODE_VOLUME_DOWN",
        }
    }

    pub fn keycode_int(&self) -> i32 {
        match self {
            AndroidKey::Back => 4,
            AndroidKey::Home => 3,
            AndroidKey::Enter => 66,
            AndroidKey::Recents => 187,
            AndroidKey::Delete => 67,
            AndroidKey::Tab => 61,
            AndroidKey::Power => 26,
            AndroidKey::VolumeUp => 24,
            AndroidKey::VolumeDown => 25,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum GuiAction {
    LaunchApp {
        query: String,
    },
    OpenUri {
        uri: String,
    },
    Tap {
        element_id: Option<u32>,
        x: Option<u16>,
        y: Option<u16>,
    },
    DoubleTap {
        element_id: Option<u32>,
        x: Option<u16>,
        y: Option<u16>,
    },
    LongPress {
        element_id: Option<u32>,
        x: Option<u16>,
        y: Option<u16>,
        duration_ms: Option<u64>,
    },
    Swipe {
        x1: u16,
        y1: u16,
        x2: u16,
        y2: u16,
        duration_ms: Option<u64>,
    },
    ScrollElement {
        #[serde(default)]
        element_id: Option<u32>,
        direction: String,
        #[serde(default)]
        amount: Option<f32>,
    },
    TypeText {
        text: String,
        #[serde(default)]
        clear_first: bool,
        #[serde(default)]
        press_enter: bool,
    },
    PressKey {
        key: AndroidKey,
    },
    WakeScreen,
    ObserveScreen {
        #[serde(default)]
        reason: Option<String>,
    },
    InspectVisual {
        #[serde(default)]
        reason: String,
    },
    ReadNotifications {
        #[serde(default)]
        limit: Option<u32>,
    },
    Clipboard {
        operation: String,
        #[serde(default)]
        text: Option<String>,
    },
    Wait {
        seconds: f32,
    },
    AskUser {
        reason: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        options: Vec<String>,
    },
    WebFetch {
        url: String,
        #[serde(default)]
        max_chars: Option<usize>,
    },
    WebSearch {
        query: String,
        #[serde(default)]
        count: Option<u32>,
    },
    Done {
        summary: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        action_cards: Vec<ActionCard>,
    },
    Fail {
        reason: String,
    },
    Shell {
        command: String,
        #[serde(default)]
        as_root: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        purpose: Option<String>,
    },
    ProbeSystem {
        #[serde(default = "default_probe_scope")]
        scope: String,
    },
    CreateKsuModule {
        id: String,
        name: String,
        version: String,
        #[serde(default)]
        version_code: Option<u32>,
        #[serde(default)]
        author: Option<String>,
        description: String,
        #[serde(default)]
        service_sh: Option<String>,
        #[serde(default)]
        post_fs_data_sh: Option<String>,
        #[serde(default)]
        action_sh: Option<String>,
        #[serde(default)]
        sepolicy_rule: Option<String>,
        #[serde(default)]
        system_prop: Option<String>,
        #[serde(default)]
        output_path: Option<String>,
    },
    KsuModule {
        operation: String,
        #[serde(default)]
        target: Option<String>,
    },
    DownloadGithubRelease {
        repo: String,
        #[serde(default)]
        asset_pattern: Option<String>,
        #[serde(default)]
        dest_dir: Option<String>,
    },
    ListSkills {
        #[serde(default)]
        query: Option<String>,
    },
    LoadSkill {
        skill_id: String,
    },
    SaveSkill {
        id: String,
        name: String,
        description: String,
        instructions: String,
        #[serde(default)]
        triggers: Vec<String>,
        #[serde(default)]
        tags: Vec<String>,
        #[serde(default)]
        change_note: Option<String>,
    },
    RecordSkillLesson {
        skill_id: String,
        lesson: String,
        #[serde(default)]
        kind: String,
    },
    DevSdkStatus,
    DevInstallSdk {
        #[serde(default)]
        repo: Option<String>,
        #[serde(default)]
        asset_pattern: Option<String>,
        #[serde(default)]
        local_archive: Option<String>,
    },
    DevInitProject {
        project_id: String,
        app_name: String,
        package_name: String,
        #[serde(default)]
        min_sdk: Option<u32>,
        #[serde(default)]
        target_sdk: Option<u32>,
        #[serde(default)]
        template: Option<String>,
        #[serde(default)]
        target_packages: Vec<String>,
        #[serde(default)]
        description: Option<String>,
    },
    DevListFiles {
        #[serde(default)]
        project_id: Option<String>,
        #[serde(default)]
        include_build: bool,
    },
    DevReadFile {
        project_id: String,
        path: String,
        #[serde(default)]
        start_line: Option<usize>,
        #[serde(default)]
        end_line: Option<usize>,
    },
    DevWriteFile {
        project_id: String,
        path: String,
        content: String,
    },
    DevEditFile {
        project_id: String,
        path: String,
        old_text: String,
        new_text: String,
        #[serde(default)]
        replace_all: bool,
    },
    DevBuildApk {
        project_id: String,
        #[serde(default)]
        install: bool,
        #[serde(default)]
        clean: bool,
    },
    DevReadLogcat {
        #[serde(default)]
        package_name: Option<String>,
        #[serde(default)]
        tag: Option<String>,
        #[serde(default)]
        errors_only: bool,
        #[serde(default)]
        lines: Option<u32>,
    },
    DevInspectApp {
        #[serde(default)]
        package_name: Option<String>,
        #[serde(default)]
        mode: Option<String>,
    },
    VirtualDisplay {
        operation: String,
        #[serde(default)]
        width: Option<u32>,
        #[serde(default)]
        height: Option<u32>,
        #[serde(default)]
        dpi: Option<u32>,
    },
    ProbeForensics {
        #[serde(default = "default_forensics_focus")]
        focus: String,
        #[serde(default)]
        package_name: Option<String>,
        #[serde(default)]
        sample_secs: Option<u32>,
    },
    KvmStatus,
    KvmUsbGadget {
        profile: String,
        #[serde(default)]
        keep_adb: bool,
        #[serde(default)]
        mouse_mode: Option<String>,
        #[serde(default)]
        iso_path: Option<String>,
        #[serde(default = "default_true")]
        cdrom: bool,
        #[serde(default = "default_true")]
        read_only: bool,
    },
    KvmIso {
        operation: String,
        #[serde(default)]
        path: Option<String>,
        #[serde(default = "default_true")]
        cdrom: bool,
        #[serde(default = "default_true")]
        read_only: bool,
        #[serde(default)]
        size_mb: Option<u32>,
    },
    KvmCaptureCamera {
        #[serde(default = "default_camera_lens")]
        lens: String,
        #[serde(default)]
        reason: String,
        #[serde(default)]
        quality: Option<u8>,
    },
    KvmHidKey {
        keys: String,
        #[serde(default)]
        repeat: Option<u32>,
        #[serde(default)]
        interval_ms: Option<u64>,
        #[serde(default)]
        hold_ms: Option<u64>,
    },
    KvmHidType {
        text: String,
        #[serde(default)]
        press_enter: bool,
        #[serde(default)]
        char_delay_ms: Option<u64>,
    },
    KvmHidMouse {
        operation: String,
        #[serde(default)]
        dx: Option<i16>,
        #[serde(default)]
        dy: Option<i16>,
        #[serde(default)]
        x: Option<u16>,
        #[serde(default)]
        y: Option<u16>,
        #[serde(default)]
        wheel: Option<i8>,
        #[serde(default)]
        button: Option<String>,
        #[serde(default)]
        repeat: Option<u32>,
        #[serde(default)]
        interval_ms: Option<u64>,
    },
    PilotAnalyzeApk {
        package_name: String,
        #[serde(default = "default_pilot_analyze_mode")]
        mode: String,
        #[serde(default)]
        query: Option<String>,
        #[serde(default)]
        class_name: Option<String>,
        #[serde(default)]
        method_name: Option<String>,
        #[serde(default)]
        limit: Option<usize>,
    },
    PilotStatus,
    PilotRules {
        operation: String,
        package_name: String,
        #[serde(default)]
        rule_json: Option<String>,
        #[serde(default)]
        rule_id: Option<String>,
        #[serde(default)]
        enabled: Option<bool>,
        #[serde(default)]
        restart_target: bool,
    },
    PilotScripts {
        operation: String,
        package_name: String,
        #[serde(default)]
        script_id: Option<String>,
        #[serde(default)]
        restart_target: bool,
    },
    PilotDeployScript {
        package_name: String,
        script_id: String,
        #[serde(default)]
        class_name: Option<String>,
        java_source: String,
        #[serde(default)]
        restart_target: bool,
    },
    PilotReadLogs {
        package_name: String,
        #[serde(default)]
        lines: Option<u32>,
    },
    ReadSpilledOutput {
        spill_id: String,
        #[serde(default)]
        query: Option<String>,
        #[serde(default)]
        start_line: Option<usize>,
        #[serde(default)]
        max_lines: Option<usize>,
    },
    MemorySave {
        #[serde(default = "default_memory_category")]
        category: String,
        key: String,
        content: String,
        #[serde(default)]
        tags: Vec<String>,
    },
    MemorySearch {
        #[serde(default)]
        query: Option<String>,
        #[serde(default)]
        category: Option<String>,
        #[serde(default)]
        limit: Option<usize>,
    },
    MemoryDelete {
        id: String,
    },
    MemoryConsolidate {
        #[serde(default)]
        mode: Option<String>,
        #[serde(default)]
        dry_run: bool,
    },
    CalendarListEvents {
        #[serde(default)]
        start: Option<String>,
        #[serde(default)]
        end: Option<String>,
        #[serde(default)]
        query: Option<String>,
        #[serde(default)]
        limit: Option<usize>,
    },
    ContactsSearch {
        query: String,
        #[serde(default)]
        limit: Option<usize>,
    },
    LocalDocsSearch {
        #[serde(default)]
        query: Option<String>,
        #[serde(default)]
        subdir: Option<String>,
        #[serde(default)]
        limit: Option<usize>,
    },
    LocalDocsRead {
        path: String,
        #[serde(default)]
        page: Option<u32>,
        #[serde(default)]
        max_chars: Option<usize>,
    },
    SchedulerList,
    SchedulerUpsert {
        #[serde(default)]
        id: Option<String>,
        name: String,
        trigger_type: String,
        #[serde(default)]
        cron_expr: Option<String>,
        #[serde(default)]
        missed_policy: Option<String>,
        #[serde(default)]
        event_rule_json: Option<String>,
        prompt: String,
        #[serde(default)]
        profile: Option<String>,
        #[serde(default)]
        display_target: Option<String>,
        #[serde(default)]
        policy_mode: Option<String>,
        #[serde(default)]
        cooldown_secs: Option<u64>,
        #[serde(default)]
        quiet_hours: Option<String>,
        #[serde(default)]
        max_runs_per_day: Option<u32>,
        #[serde(default)]
        max_prompt_tokens: Option<u64>,
        #[serde(default)]
        approval_timeout_secs: Option<u64>,
        #[serde(default = "default_true_bool")]
        enabled: bool,
    },
    SchedulerDelete {
        id: String,
    },
    SchedulerToggle {
        id: String,
        enabled: bool,
    },
    UpdateTodo {
        items: Vec<TodoItem>,
    },
    JobStart {
        kind: String,
        #[serde(default)]
        label: Option<String>,
        #[serde(default)]
        command: Option<String>,
        #[serde(default)]
        as_root: bool,
        #[serde(default)]
        purpose: Option<String>,
        #[serde(default)]
        project_id: Option<String>,
        #[serde(default)]
        install: bool,
        #[serde(default)]
        clean: bool,
        #[serde(default)]
        focus: Option<String>,
        #[serde(default)]
        package_name: Option<String>,
        #[serde(default)]
        sample_secs: Option<u32>,
        #[serde(default)]
        lines: Option<u32>,
    },
    JobStatus {
        #[serde(default)]
        job_id: Option<String>,
        #[serde(default)]
        wait_secs: Option<u64>,
    },
    JobCancel {
        job_id: String,
    },
    DelegateSubagent {
        goal: String,
        #[serde(default)]
        profile: Option<String>,
        #[serde(default)]
        model: Option<String>,
        #[serde(default)]
        virtual_display: bool,
        #[serde(default)]
        max_steps: Option<u32>,
    },
    McpListTools {
        #[serde(default)]
        server_id: Option<String>,
        #[serde(default)]
        group: Option<String>,
        #[serde(default)]
        tag: Option<String>,
        #[serde(default)]
        refresh: bool,
    },
    McpCallTool {
        server_id: String,
        tool_name: String,
        #[serde(default)]
        arguments_json: String,
    },
    SshListHosts {
        #[serde(default)]
        group: Option<String>,
        #[serde(default)]
        tag: Option<String>,
    },
    SshExec {
        host_id: String,
        command: String,
        #[serde(default)]
        timeout_secs: Option<u64>,
        #[serde(default)]
        purpose: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActionCard {
    pub label: String,
    pub prompt: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
}

fn default_todo_status() -> String {
    "pending".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TodoItem {
    pub id: String,
    pub title: String,
    #[serde(default = "default_todo_status")]
    pub status: String,
}

fn default_probe_scope() -> String {
    "all".to_string()
}

fn default_forensics_focus() -> String {
    "all".to_string()
}

fn default_camera_lens() -> String {
    "back".to_string()
}

fn default_pilot_analyze_mode() -> String {
    "summary".to_string()
}

fn default_memory_category() -> String {
    "note".to_string()
}

fn default_true_bool() -> bool {
    true
}

impl GuiAction {
    /// Returns true for non-GUI system/root tools that do not mutate the screen hierarchy,
    /// so the agent loop can skip settle sleep & UI dump and avoid false stuck-GUI warnings.
    pub fn is_system_tool(&self) -> bool {
        matches!(
            self,
            GuiAction::Shell { .. }
                | GuiAction::ProbeSystem { .. }
                | GuiAction::ProbeForensics { .. }
                | GuiAction::CreateKsuModule { .. }
                | GuiAction::KsuModule { .. }
                | GuiAction::DownloadGithubRelease { .. }
                | GuiAction::ReadNotifications { .. }
                | GuiAction::Clipboard { .. }
                | GuiAction::ListSkills { .. }
                | GuiAction::LoadSkill { .. }
                | GuiAction::SaveSkill { .. }
                | GuiAction::RecordSkillLesson { .. }
                | GuiAction::DevSdkStatus
                | GuiAction::DevInstallSdk { .. }
                | GuiAction::DevInitProject { .. }
                | GuiAction::DevListFiles { .. }
                | GuiAction::DevReadFile { .. }
                | GuiAction::DevWriteFile { .. }
                | GuiAction::DevEditFile { .. }
                | GuiAction::DevBuildApk { .. }
                | GuiAction::DevReadLogcat { .. }
                | GuiAction::DevInspectApp { .. }
                | GuiAction::VirtualDisplay { .. }
                | GuiAction::KvmStatus
                | GuiAction::KvmUsbGadget { .. }
                | GuiAction::KvmIso { .. }
                | GuiAction::KvmCaptureCamera { .. }
                | GuiAction::KvmHidKey { .. }
                | GuiAction::KvmHidType { .. }
                | GuiAction::KvmHidMouse { .. }
                | GuiAction::PilotAnalyzeApk { .. }
                | GuiAction::PilotStatus
                | GuiAction::PilotRules { .. }
                | GuiAction::PilotScripts { .. }
                | GuiAction::PilotDeployScript { .. }
                | GuiAction::PilotReadLogs { .. }
                | GuiAction::ReadSpilledOutput { .. }
                | GuiAction::MemorySave { .. }
                | GuiAction::MemorySearch { .. }
                | GuiAction::MemoryDelete { .. }
                | GuiAction::MemoryConsolidate { .. }
                | GuiAction::CalendarListEvents { .. }
                | GuiAction::ContactsSearch { .. }
                | GuiAction::LocalDocsSearch { .. }
                | GuiAction::LocalDocsRead { .. }
                | GuiAction::SchedulerList
                | GuiAction::SchedulerUpsert { .. }
                | GuiAction::SchedulerDelete { .. }
                | GuiAction::SchedulerToggle { .. }
                | GuiAction::UpdateTodo { .. }
                | GuiAction::JobStart { .. }
                | GuiAction::JobStatus { .. }
                | GuiAction::JobCancel { .. }
                | GuiAction::DelegateSubagent { .. }
                | GuiAction::McpListTools { .. }
                | GuiAction::McpCallTool { .. }
                | GuiAction::SshListHosts { .. }
                | GuiAction::SshExec { .. }
                | GuiAction::WebFetch { .. }
                | GuiAction::WebSearch { .. }
        )
    }

    /// Returns true if this action references an element_id from a snapshot.
    pub fn uses_element_id(&self) -> bool {
        matches!(
            self,
            GuiAction::Tap {
                element_id: Some(_),
                ..
            } | GuiAction::DoubleTap {
                element_id: Some(_),
                ..
            } | GuiAction::LongPress {
                element_id: Some(_),
                ..
            } | GuiAction::ScrollElement {
                element_id: Some(_),
                ..
            }
        )
    }

    /// Returns true if this action physically touches the screen (used for floating overlay avoidance).
    pub fn target_norm_point(&self, snap: &UiSnapshot) -> Option<(u16, u16)> {
        match self {
            GuiAction::Tap { element_id, x, y }
            | GuiAction::DoubleTap { element_id, x, y }
            | GuiAction::LongPress {
                element_id, x, y, ..
            } => {
                if let Some(id) = element_id {
                    snap.find_node(*id).map(|n| n.norm_center())
                } else {
                    x.zip(*y)
                }
            }
            GuiAction::Swipe { x1, y1, .. } => Some((*x1, *y1)),
            GuiAction::ScrollElement { element_id, .. } => element_id
                .and_then(|id| snap.find_node(id))
                .map(|n| n.norm_center())
                .or(Some((500, 500))),
            _ => None,
        }
    }

    /// Compact signature string for cycle / repetition detection.
    pub fn action_signature(&self) -> String {
        match self {
            GuiAction::LaunchApp { query } => format!("launch:{}", query.to_lowercase()),
            GuiAction::OpenUri { uri } => format!("uri:{}", uri),
            GuiAction::Tap { element_id, x, y } => format!("tap:{:?}:{:?},{:?}", element_id, x, y),
            GuiAction::DoubleTap { element_id, x, y } => {
                format!("dtap:{:?}:{:?},{:?}", element_id, x, y)
            }
            GuiAction::LongPress {
                element_id, x, y, ..
            } => format!("lpress:{:?}:{:?},{:?}", element_id, x, y),
            GuiAction::Swipe { x1, y1, x2, y2, .. } => {
                format!("swipe:{},{},{},{}", x1, y1, x2, y2)
            }
            GuiAction::ScrollElement {
                element_id,
                direction,
                ..
            } => format!("scroll:{:?}:{}", element_id, direction),
            GuiAction::TypeText { text, .. } => format!("type:{}", text.len()),
            GuiAction::PressKey { key } => format!("key:{:?}", key),
            GuiAction::Wait { .. } => "wait".to_string(),
            GuiAction::ObserveScreen { .. } => "observe_screen".to_string(),
            GuiAction::InspectVisual { .. } => "visual".to_string(),
            GuiAction::WakeScreen => "wake".to_string(),
            GuiAction::ReadNotifications { .. } => "notifs".to_string(),
            GuiAction::Clipboard { operation, .. } => format!("clip:{}", operation),
            GuiAction::Shell { command, .. } => format!("shell:{}", command),
            GuiAction::ProbeSystem { scope } => format!("probe:{}", scope),
            GuiAction::CreateKsuModule { id, .. } => format!("mkmod:{}", id),
            GuiAction::KsuModule { operation, target } => {
                format!("ksumod:{}:{:?}", operation, target)
            }
            GuiAction::DownloadGithubRelease { repo, .. } => format!("gh:{}", repo),
            GuiAction::ListSkills { query } => format!("skills:list:{:?}", query),
            GuiAction::LoadSkill { skill_id } => format!("skills:load:{}", skill_id),
            GuiAction::SaveSkill { id, .. } => format!("skills:save:{}", id),
            GuiAction::RecordSkillLesson { skill_id, .. } => {
                format!("skills:lesson:{}", skill_id)
            }
            GuiAction::DevSdkStatus => "dev:sdk_status".to_string(),
            GuiAction::DevInstallSdk {
                repo,
                local_archive,
                ..
            } => format!("dev:install_sdk:{:?}:{:?}", repo, local_archive),
            GuiAction::DevInitProject { project_id, .. } => format!("dev:init:{}", project_id),
            GuiAction::DevListFiles { project_id, .. } => format!("dev:list:{:?}", project_id),
            GuiAction::DevReadFile {
                project_id, path, ..
            } => format!("dev:read:{}:{}", project_id, path),
            GuiAction::DevWriteFile {
                project_id, path, ..
            } => format!("dev:write:{}:{}", project_id, path),
            GuiAction::DevEditFile {
                project_id, path, ..
            } => format!("dev:edit:{}:{}", project_id, path),
            GuiAction::DevBuildApk {
                project_id,
                install,
                ..
            } => format!("dev:build:{}:{}", project_id, install),
            GuiAction::DevReadLogcat { package_name, .. } => {
                format!("dev:logcat:{:?}", package_name)
            }
            GuiAction::DevInspectApp {
                package_name, mode, ..
            } => format!("dev:inspect:{:?}:{:?}", package_name, mode),
            GuiAction::VirtualDisplay { operation, .. } => format!("vdisplay:{}", operation),
            GuiAction::ProbeForensics {
                focus,
                package_name,
                ..
            } => format!("forensics:{}:{:?}", focus, package_name),
            GuiAction::KvmStatus => "kvm:status".to_string(),
            GuiAction::KvmUsbGadget { profile, .. } => format!("kvm:gadget:{}", profile),
            GuiAction::KvmIso { operation, path, .. } => format!("kvm:iso:{}:{:?}", operation, path),
            GuiAction::KvmCaptureCamera { lens, .. } => format!("kvm:camera:{}", lens),
            GuiAction::KvmHidKey { keys, .. } => format!("kvm:key:{}", keys),
            GuiAction::KvmHidType { text, .. } => format!("kvm:type:{}", text.len()),
            GuiAction::KvmHidMouse { operation, .. } => format!("kvm:mouse:{}", operation),
            GuiAction::PilotAnalyzeApk {
                package_name, mode, ..
            } => format!("pilot:analyze:{}:{}", package_name, mode),
            GuiAction::PilotStatus => "pilot:status".to_string(),
            GuiAction::PilotRules {
                operation,
                package_name,
                ..
            } => format!("pilot:rules:{}:{}", package_name, operation),
            GuiAction::PilotScripts {
                operation,
                package_name,
                script_id,
                ..
            } => format!("pilot:scripts:{}:{}:{:?}", package_name, operation, script_id),
            GuiAction::PilotDeployScript {
                package_name,
                script_id,
                ..
            } => format!("pilot:script:{}:{}", package_name, script_id),
            GuiAction::PilotReadLogs { package_name, .. } => format!("pilot:logs:{}", package_name),
            GuiAction::ReadSpilledOutput {
                spill_id,
                query,
                start_line,
                ..
            } => format!("spill:read:{}:{:?}:{:?}", spill_id, query, start_line),
            GuiAction::MemorySave { category, key, .. } => {
                format!("memory:save:{}:{}", category, key)
            }
            GuiAction::MemorySearch {
                query, category, ..
            } => format!("memory:search:{:?}:{:?}", category, query),
            GuiAction::MemoryDelete { id } => format!("memory:delete:{}", id),
            GuiAction::MemoryConsolidate { mode, dry_run } => format!(
                "memory:consolidate:{}:{}",
                mode.as_deref().unwrap_or("local"),
                dry_run
            ),
            GuiAction::CalendarListEvents {
                start, end, query, ..
            } => format!("personal:calendar:{:?}:{:?}:{:?}", start, end, query),
            GuiAction::ContactsSearch { query, .. } => {
                format!("personal:contacts:{}", query.trim().len())
            }
            GuiAction::LocalDocsSearch { query, subdir, .. } => {
                format!("personal:docs_search:{:?}:{:?}", subdir, query)
            }
            GuiAction::LocalDocsRead { path, page, .. } => {
                format!("personal:docs_read:{}:{:?}", path.trim(), page)
            }
            GuiAction::SchedulerList => "scheduler:list".to_string(),
            GuiAction::SchedulerUpsert {
                name, trigger_type, ..
            } => format!("scheduler:upsert:{}:{}", trigger_type, name.trim()),
            GuiAction::SchedulerDelete { id } => format!("scheduler:delete:{}", id.trim()),
            GuiAction::SchedulerToggle { id, enabled } => {
                format!("scheduler:toggle:{}:{}", id.trim(), enabled)
            }
            GuiAction::UpdateTodo { items } => format!("todo:update:{}", items.len()),
            GuiAction::JobStart { kind, label, .. } => format!("job:start:{}:{:?}", kind, label),
            GuiAction::JobStatus { job_id, .. } => format!("job:status:{:?}", job_id),
            GuiAction::JobCancel { job_id } => format!("job:cancel:{}", job_id),
            GuiAction::DelegateSubagent {
                goal,
                profile,
                virtual_display,
                ..
            } => format!("subagent:{:?}:{}:{}", profile, virtual_display, goal.len()),
            GuiAction::McpListTools {
                server_id,
                group,
                tag,
                ..
            } => format!("mcp:list:{:?}:{:?}:{:?}", server_id, group, tag),
            GuiAction::McpCallTool {
                server_id,
                tool_name,
                ..
            } => format!("mcp:call:{}:{}", server_id, tool_name),
            GuiAction::SshListHosts { group, tag } => {
                format!("ssh:list:{:?}:{:?}", group, tag)
            }
            GuiAction::SshExec {
                host_id, command, ..
            } => format!("ssh:exec:{}:{}", host_id, command),
            GuiAction::AskUser { .. } => "ask_user".to_string(),
            GuiAction::WebFetch { url, .. } => format!("web:fetch:{}", url),
            GuiAction::WebSearch { query, .. } => format!("web:search:{}", query),
            GuiAction::Done { .. } => "done".to_string(),
            GuiAction::Fail { .. } => "fail".to_string(),
        }
    }

    /// Map a `GuiAction::JobStart` into the exact underlying `GuiAction` so `mh-policy` and
    /// `mh-core`'s background `JobManager` always evaluate and execute the identical action.
    pub fn resolve_job_inner_action(&self) -> std::result::Result<GuiAction, String> {
        let GuiAction::JobStart {
            kind,
            command,
            as_root,
            purpose,
            project_id,
            install,
            clean,
            focus,
            package_name,
            sample_secs,
            lines,
            ..
        } = self
        else {
            return Err("not a job_start action".to_string());
        };

        match kind.trim().to_ascii_lowercase().as_str() {
            "shell" => {
                let cmd = command
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| "job_start(kind='shell') requires 'command'".to_string())?;
                Ok(GuiAction::Shell {
                    command: cmd.to_string(),
                    as_root: *as_root,
                    purpose: purpose.clone(),
                })
            }
            "dev_build_apk" | "build_apk" => {
                let pid = project_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| "job_start(kind='dev_build_apk') requires 'project_id'".to_string())?;
                Ok(GuiAction::DevBuildApk {
                    project_id: pid.to_string(),
                    install: *install,
                    clean: *clean,
                })
            }
            "forensics" | "probe_forensics" => Ok(GuiAction::ProbeForensics {
                focus: focus
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("all")
                    .to_string(),
                package_name: package_name.clone(),
                sample_secs: *sample_secs,
            }),
            "logcat" | "dev_read_logcat" => Ok(GuiAction::DevReadLogcat {
                package_name: package_name.clone(),
                tag: None,
                errors_only: false,
                lines: *lines,
            }),
            other => Err(format!(
                "unsupported job_start kind '{}' (expected shell | dev_build_apk | forensics | logcat)",
                other
            )),
        }
    }
}
}
pub use types::*;
mod som {
use crate::types::{Bounds, ScreenSize, UiNode, UiSnapshot};
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;

pub const MAX_SOM_MARKS: usize = 60;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SomMark {
    pub id: u32,
    pub bounds: Bounds,
    pub norm_bounds: [u16; 4],
    /// Visual category: "edit" | "click" | "scroll" | "info"
    pub kind: String,
}

impl SomMark {
    pub fn norm_center(&self) -> (u16, u16) {
        let [x1, y1, x2, y2] = self.norm_bounds;
        (
            ((x1 as u32 + x2 as u32) / 2) as u16,
            ((y1 as u32 + y2 as u32) / 2) as u16,
        )
    }

    /// Minimal coordinate + tag payload passed to Android `DeviceBridge` (never carries node text/passwords).
    pub fn to_bridge_json(&self) -> serde_json::Value {
        serde_json::json!({
            "id": self.id,
            "l": self.bounds.left,
            "t": self.bounds.top,
            "r": self.bounds.right,
            "b": self.bounds.bottom,
            "k": self.kind,
        })
    }
}

/// Select up to `MAX_SOM_MARKS` non-huge visible UI nodes for Set-of-Mark screenshot boxing,
/// preserving exact `UiNode::id` values 1:1 so `tap(element_id=N)` works seamlessly.
pub fn select_som_marks(nodes: &[UiNode], screen: ScreenSize) -> Vec<SomMark> {
    let screen_area = (screen.width as u64).max(1) * (screen.height as u64).max(1);
    let allow_huge = nodes.len() <= 3;

    let mut candidates: Vec<(u8, SomMark)> = Vec::with_capacity(nodes.len());
    for n in nodes {
        if !n.bounds.is_valid() {
            continue;
        }
        let area = (n.bounds.width() as u64) * (n.bounds.height() as u64);
        if !allow_huge && (area * 100 / screen_area) >= 85 {
            continue;
        }
        let (priority, kind) = if n.editable {
            (0u8, "edit")
        } else if n.clickable || n.long_clickable || n.checkable {
            (0u8, "click")
        } else if n.scrollable {
            (1u8, "scroll")
        } else {
            (2u8, "info")
        };
        candidates.push((
            priority,
            SomMark {
                id: n.id,
                bounds: n.bounds,
                norm_bounds: n.norm_bounds,
                kind: kind.to_string(),
            },
        ));
    }

    if candidates.len() > MAX_SOM_MARKS {
        candidates.sort_by_key(|(prio, m)| (*prio, m.bounds.top, m.bounds.left));
        candidates.truncate(MAX_SOM_MARKS);
    }

    let mut out: Vec<SomMark> = candidates.into_iter().map(|(_, m)| m).collect();
    out.sort_by_key(|m| m.id);
    out
}

/// Format a compact legend mapping SoM mark numbers to centers and redacted display labels.
pub fn format_som_legend(snap: &UiSnapshot, marks: &[SomMark]) -> String {
    if snap.is_privacy_blocked() || marks.is_empty() {
        return String::new();
    }
    let mut out = String::from("SoM Element Index (use `tap(element_id=N)` directly):");
    for m in marks.iter().take(40) {
        let (cx, cy) = m.norm_center();
        if let Some(node) = snap.find_node(m.id) {
            let label = node.display_label();
            if label.is_empty() {
                let _ = write!(out, "\n  [{}]@({},{}) {}", m.id, cx, cy, node.class_short);
            } else {
                let clean = label.replace('\n', " ");
                let clipped = clip_chars(&clean, 40);
                let _ = write!(out, "\n  [{}]@({},{}) \"{}\"", m.id, cx, cy, clipped);
            }
        } else {
            let _ = write!(out, "\n  [{}]@({},{}) {}", m.id, cx, cy, m.kind);
        }
    }
    if marks.len() > 40 {
        let _ = write!(out, "\n  ... (+{} more marks)", marks.len() - 40);
    }
    out
}

fn clip_chars(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        t.push('…');
        t
    }
}

}
pub mod local_docs {
use serde::{Serialize, Deserialize}; use std::path::{Component,Path,PathBuf};
pub fn default_local_docs_allowlist() -> Vec<String> {
    vec![
        "/sdcard/Documents".to_string(),
        "/sdcard/Download".to_string(),
        "/sdcard/Notes".to_string(),
        "/storage/emulated/0/Documents".to_string(),
        "/storage/emulated/0/Download".to_string(),
        "/storage/emulated/0/Notes".to_string(),
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalDocMatch {
    pub path: String,
    pub name: String,
    pub ext: String,
    pub size_bytes: u64,
    pub modified_epoch_ms: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snippet: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalDocContent {
    pub path: String,
    pub format: String,
    pub size_bytes: u64,
    pub total_chars: usize,
    pub truncated: bool,
    pub content: String,
    #[serde(default)]
    pub hint: Option<String>,
}

/// Fast lexical path sandbox check blocking traversal (`..`), system/app-private directories,
/// and sensitive credential/config filenames before any filesystem syscall.
pub fn is_forbidden_doc_path_syntax(raw_path: &str) -> Option<String> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() {
        return Some("empty path is forbidden".to_string());
    }
    if trimmed.chars().any(|c| c == '\0' || c.is_control()) {
        return Some("control or NUL characters are forbidden in path".to_string());
    }
    let normalized = trimmed.replace('\\', "/");
    if normalized
        .split('/')
        .any(|seg| seg == "..")
        || Path::new(&normalized)
            .components()
            .any(|c| matches!(c, Component::ParentDir))
    {
        return Some(format!("path traversal '..' is forbidden in '{}'", trimmed));
    }

    let low = normalized.to_ascii_lowercase();
    for blocked_prefix in [
        "/data/",
        "/proc/",
        "/sys/",
        "/dev/",
        "/etc/",
        "/system/",
        "/vendor/",
        "/apex/",
        "/root/",
    ] {
        let exact = blocked_prefix.trim_end_matches('/');
        if low == exact || low.starts_with(blocked_prefix) {
            return Some(format!(
                "system/private directory '{}' is forbidden by local_docs sandbox",
                exact
            ));
        }
    }

    let file_name = Path::new(&normalized)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if matches!(
        file_name.as_str(),
        ".env"
            | "id_rsa"
            | "id_ed25519"
            | "id_ecdsa"
            | "minharness.toml"
            | "secrets.vault.enc"
            | ".auth_token"
            | "auth.json"
            | "cookies.sqlite"
            | "shadow"
    ) || file_name.starts_with(".env.")
    {
        return Some(format!(
            "sensitive credential/config file '{}' is forbidden",
            file_name
        ));
    }
    for ext in [".pem", ".key", ".p12", ".pfx", ".jks", ".keystore"] {
        if file_name.ends_with(ext) {
            return Some(format!(
                "sensitive key/keystore extension '{}' is forbidden",
                ext
            ));
        }
    }
    None
}

/// Check lexical prefix match against allowlist (also usable when validating remote/ADB paths).
pub fn path_matches_allowlist_lexical(raw_path: &str, allowlist: &[String]) -> bool {
    let norm = raw_path.trim().replace('\\', "/");
    allowlist.iter().any(|root| {
        let r = root.trim().trim_end_matches('/').replace('\\', "/");
        !r.is_empty()
            && (norm == r || norm.starts_with(&format!("{}/", r)))
    })
}

}
mod config {
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PolicyMode {
    ObserveOnly,
    SafeGui,
    FullAuto,
}

impl Default for PolicyMode {
    fn default() -> Self {
        Self::SafeGui
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RiskLevel {
    Low,
    Medium,
    High,
    Critical,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum PolicyDecision {
    Allow,
    RequireApproval { reason: String, risk: RiskLevel },
    Deny { reason: String },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ShellApprovalMode {
    #[default]
    DangerousOnly,
    Always,
}

fn default_true() -> bool {
    true
}

fn default_local_docs_allowlist() -> Vec<String> {
    mh_android::local_docs::default_local_docs_allowlist()
}

pub fn default_privacy_blocked_packages() -> Vec<String> {
    [
        "com.agilebits.onepassword",
        "com.x8bit.bitwarden",
        "keepass2android.keepass2android",
        "com.kunzisoft.keepass.free",
        "com.google.android.apps.authenticator2",
        "com.beemdevelopment.aegis",
        "com.authy.authy",
        "com.azure.authenticator",
        "com.lastpass.lpandroid",
        "com.dashlane",
        "com.icbc",
        "com.chinamworld.main",
        "com.android.bankabc",
        "com.chinamworld.bocmbci",
        "cmb.pb",
        "com.pingan.paces.ccms",
        "com.bankcomm.Bankcomm",
        "cn.com.spdb.mobilebank.per",
        "com.ecitic.bank.mobile",
        "com.cib.cibmb",
    ]
    .iter()
    .map(|s| (*s).to_string())
    .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyConfig {
    pub mode: PolicyMode,
    /// DangerousOnly automatically executes routine local shell commands.
    #[serde(default)]
    pub shell_approval_mode: ShellApprovalMode,
    #[serde(default)]
    pub shell_approval_patterns: Vec<String>,
    #[serde(default)]
    pub shell_denied_patterns: Vec<String>,
    #[serde(default)]
    pub extra_sensitive_keywords: Vec<String>,
    #[serde(default)]
    pub extra_sensitive_packages: Vec<String>,
    /// Even in FullAuto mode, still require confirmation on payment/transfer/factory-reset/password UI elements.
    #[serde(default = "default_true")]
    pub full_auto_protect_payments: bool,
    /// Apps whose UI tree and screenshots must never leave the device.
    #[serde(default = "default_privacy_blocked_packages")]
    pub privacy_blocked_packages: Vec<String>,
    /// Redact common API keys, Bearer tokens, SMS OTP codes, card numbers, and ID numbers before LLM upload.
    #[serde(default)]
    pub redact_pii_before_llm: bool,
    /// Enable read-only calendar access (`calendar_list_events`).
    #[serde(default = "default_true")]
    pub allow_calendar_read: bool,
    /// Enable read-only keyword contacts search (`contacts_search`).
    #[serde(default = "default_true")]
    pub allow_contacts_read: bool,
    /// Enable read-only sandboxed local document search/read (`local_docs_*`).
    #[serde(default = "default_true")]
    pub allow_local_docs_read: bool,
    /// Directory allowlist enforced on all `local_docs_*` reads and searches.
    #[serde(default = "default_local_docs_allowlist")]
    pub local_docs_allowlist: Vec<String>,
}

impl Default for PolicyConfig {
    fn default() -> Self {
        Self {
            mode: PolicyMode::SafeGui,
            shell_approval_mode: ShellApprovalMode::DangerousOnly,
            shell_approval_patterns: Vec::new(),
            shell_denied_patterns: Vec::new(),
            extra_sensitive_keywords: Vec::new(),
            extra_sensitive_packages: Vec::new(),
            full_auto_protect_payments: true,
            privacy_blocked_packages: default_privacy_blocked_packages(),
            redact_pii_before_llm: false,
            allow_calendar_read: true,
            allow_contacts_read: true,
            allow_local_docs_read: true,
            local_docs_allowlist: default_local_docs_allowlist(),
        }
    }
}

/// Hard-coded destructive shell patterns evaluated on normalized commands (ALWAYS denied regardless of mode).
pub(crate) const FORBIDDEN_SHELL_PATTERNS: &[&str] = &[
    "/dev/block",
    "mkfs",
    "dd if=",
    "dd of=",
    "wipe ",
    "format ",
    "fastboot",
    "reboot",
    "setenforce 0",
    "pm uninstall",
    "pm clear",
    "flash_image",
    "mke2fs",
    "blkdiscard",
    "sgdisk",
];

/// Obfuscated or privilege-bypassing shell constructs blocked in raw `shell` tool.
pub(crate) const FORBIDDEN_SHELL_BYPASSES: &[&str] = &[
    "| sh",
    "| bash",
    "| ash",
    "| /system/bin/sh",
    "base64 -d",
    "base64 --decode",
    "eval ",
    "ksud ",
    "/data/adb/ksud",
    "/data/adb/ksu/bin/ksud",
];

/// URI schemes that trigger real-world financial/telephony/system side-effects.
pub(crate) const SENSITIVE_URI_SCHEMES: &[&str] = &[
    "tel:",
    "sms:",
    "smsto:",
    "alipays:",
    "alipay:",
    "weixin:",
    "intent:",
    "file:",
    "content:",
    "market:",
    "package:",
    "javascript:",
];

/// GUI action labels that indicate financial, authentication, or destructive intent.
pub(crate) const SENSITIVE_GUI_KEYWORDS: &[&str] = &[
    "确认支付",
    "立即支付",
    "立即付款",
    "确认付款",
    "去支付",
    "免密支付",
    "刷脸支付",
    "指纹支付",
    "确认转账",
    "转账",
    "发红包",
    "塞钱进红包",
    "提交订单",
    "确认下单",
    "输入密码",
    "支付密码",
    "确认删除",
    "彻底删除",
    "永久删除",
    "清空聊天记录",
    "卸载",
    "恢复出厂",
    "清除所有数据",
    "清除全部数据",
    "格式化",
    "授予root",
    "允许安装",
    "pay now",
    "confirm payment",
    "send money",
    "transfer",
    "uninstall",
    "factory reset",
    "erase all data",
];

/// Packages where clicking action buttons warrants human confirmation in SafeGui mode.
pub(crate) const SENSITIVE_PACKAGES: &[&str] = &[
    "me.weishu.kernelsu",
    "com.rifsxd.ksunext",
    "me.bmax.apatch",
    "com.topjohnwu.magisk",
    "com.android.packageinstaller",
    "com.google.android.packageinstaller",
    "com.android.vending",
];

}
pub use config::*;
mod model {
use serde::{Serialize,Deserialize}; use serde_json::Value; use std::collections::HashMap;
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDefinition {
    #[serde(rename = "type")]
    pub kind: String,
    pub function: FunctionDefinition,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FunctionDefinition {
    pub name: String,
    pub description: String,
    pub parameters: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub function: FunctionCall,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FunctionCall {
    pub name: String,
    pub arguments: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageUrlPart {
    pub url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ContentPart {
    Text { text: String },
    ImageUrl { image_url: ImageUrlPart },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum MessageContent {
    Text(String),
    Parts(Vec<ContentPart>),
}

impl MessageContent {
    pub fn as_text(&self) -> Option<&str> {
        match self {
            MessageContent::Text(s) => Some(s.as_str()),
            MessageContent::Parts(parts) => parts.iter().find_map(|p| match p {
                ContentPart::Text { text } => Some(text.as_str()),
                _ => None,
            }),
        }
    }

    pub fn combined_text(&self) -> String {
        match self {
            MessageContent::Text(s) => s.clone(),
            MessageContent::Parts(parts) => parts
                .iter()
                .filter_map(|p| match p {
                    ContentPart::Text { text } => Some(text.as_str()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join("\n"),
        }
    }

    pub fn approx_len(&self) -> usize {
        match self {
            MessageContent::Text(s) => s.len(),
            MessageContent::Parts(parts) => parts
                .iter()
                .map(|p| match p {
                    ContentPart::Text { text } => text.len(),
                    ContentPart::ImageUrl { .. } => 2000,
                })
                .sum(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<MessageContent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasoning_content: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ToolCall>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
}

impl ChatMessage {
    pub fn system(content: impl Into<String>) -> Self {
        Self {
            role: "system".to_string(),
            content: Some(MessageContent::Text(content.into())),
            reasoning_content: None,
            tool_calls: None,
            tool_call_id: None,
        }
    }

    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: "user".to_string(),
            content: Some(MessageContent::Text(content.into())),
            reasoning_content: None,
            tool_calls: None,
            tool_call_id: None,
        }
    }

    pub fn user_with_image(
        text: impl Into<String>,
        mime_type: &str,
        image_base64: &str,
    ) -> Self {
        let data_url = format!("data:{};base64,{}", mime_type, image_base64);
        Self {
            role: "user".to_string(),
            content: Some(MessageContent::Parts(vec![
                ContentPart::Text { text: text.into() },
                ContentPart::ImageUrl {
                    image_url: ImageUrlPart {
                        url: data_url,
                        detail: Some("low".to_string()),
                    },
                },
            ])),
            reasoning_content: None,
            tool_calls: None,
            tool_call_id: None,
        }
    }

    pub fn assistant(
        content: Option<String>,
        reasoning_content: Option<String>,
        tool_calls: Option<Vec<ToolCall>>,
    ) -> Self {
        Self {
            role: "assistant".to_string(),
            content: content.map(MessageContent::Text),
            reasoning_content,
            tool_calls,
            tool_call_id: None,
        }
    }

    pub fn tool_result(tool_call_id: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            role: "tool".to_string(),
            content: Some(MessageContent::Text(content.into())),
            reasoning_content: None,
            tool_calls: None,
            tool_call_id: Some(tool_call_id.into()),
        }
    }

    pub fn approx_chars(&self) -> usize {
        self.content.as_ref().map(|c| c.approx_len()).unwrap_or(0)
            + self
                .reasoning_content
                .as_ref()
                .map(|r| r.len())
                .unwrap_or(0)
            + self
                .tool_calls
                .as_ref()
                .map(|tcs| {
                    tcs.iter()
                        .map(|t| t.function.name.len() + t.function.arguments.len() + 32)
                        .sum()
                })
                .unwrap_or(0)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TokenUsage {
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub total_tokens: u64,
    #[serde(default)]
    pub prompt_cache_hit_tokens: u64,
    #[serde(default)]
    pub prompt_cache_miss_tokens: u64,
}
/// Default synthetic result injected when repairing an interrupted or corrupted tool-call history.
pub const INTERRUPTED_TOOL_RESULT: &str =
    "Skipped: task was interrupted before this tool call completed.";

/// Repairs `messages` so that every `assistant` message containing `tool_calls` is immediately
/// followed by one matching `role: "tool"` message per `tool_call_id`, with no interleaved `user`
/// messages and no orphaned `tool` messages.
///
/// Valid histories are returned verbatim (preserving prompt prefix caches). Corrupted histories
/// (e.g., from legacy checkpoints interrupted mid-turn or interleaved visual fallback messages)
/// are repaired in-place so all wire protocols (OpenAI Chat, DeepSeek, Responses, Anthropic,
/// Gemini) accept the conversation without HTTP 400 errors.
pub fn sanitize_tool_call_history(messages: &[ChatMessage]) -> Vec<ChatMessage> {
    let mut out = Vec::with_capacity(messages.len());
    let mut i = 0usize;

    while i < messages.len() {
        let msg = &messages[i];

        if msg.role == "assistant" {
            let has_tool_calls = msg
                .tool_calls
                .as_ref()
                .map(|tcs| !tcs.is_empty())
                .unwrap_or(false);

            if has_tool_calls {
                let mut assistant_msg = msg.clone();
                let tcs = assistant_msg.tool_calls.as_ref().unwrap();
                let expected_ids: Vec<String> = tcs.iter().map(|tc| tc.id.clone()).collect();
                let expected_set: std::collections::HashSet<&str> =
                    expected_ids.iter().map(|s| s.as_str()).collect();

                let mut matched_tools: HashMap<String, ChatMessage> =
                    HashMap::with_capacity(expected_ids.len());
                let mut deferred_users: Vec<ChatMessage> = Vec::new();

                let mut j = i + 1;
                while j < messages.len() {
                    let next = &messages[j];
                    if next.role == "assistant" || next.role == "system" {
                        break;
                    }
                    if next.role == "tool" {
                        if let Some(ref tid) = next.tool_call_id {
                            if expected_set.contains(tid.as_str())
                                && !matched_tools.contains_key(tid)
                            {
                                matched_tools.insert(tid.clone(), next.clone());
                            }
                        }
                    } else {
                        deferred_users.push(next.clone());
                    }
                    j += 1;
                }

                // Normalize any empty `tool_calls` vec just in case (already checked non-empty).
                if assistant_msg.tool_calls.as_ref().is_some_and(|v| v.is_empty()) {
                    assistant_msg.tool_calls = None;
                }
                out.push(assistant_msg);

                let mut emitted_ids = std::collections::HashSet::with_capacity(expected_ids.len());
                for tid in &expected_ids {
                    if !emitted_ids.insert(tid.as_str()) {
                        continue;
                    }
                    if let Some(tool_msg) = matched_tools.remove(tid) {
                        out.push(tool_msg);
                    } else {
                        out.push(ChatMessage::tool_result(
                            tid.clone(),
                            INTERRUPTED_TOOL_RESULT,
                        ));
                    }
                }

                out.extend(deferred_users);
                i = j;
                continue;
            }

            let mut cloned = msg.clone();
            if cloned.tool_calls.as_ref().is_some_and(|v| v.is_empty()) {
                cloned.tool_calls = None;
            }
            out.push(cloned);
            i += 1;
            continue;
        }

        if msg.role == "tool" {
            // Orphaned tool message with no preceding `assistant(tool_calls)` — drop it.
            i += 1;
            continue;
        }

        out.push(msg.clone());
        i += 1;
    }

    out
}
}
pub use model::*;
mod agent {
use serde::{Serialize,Deserialize};
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum ModelRole {
    Primary,
    Planner,
    Executor,
    Vision,
}

impl ModelRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Primary => "primary",
            Self::Planner => "planner",
            Self::Executor => "executor",
            Self::Vision => "vision",
        }
    }
}
}
mod profile {
use serde::{Deserialize, Serialize};

/// Scenario profile controlling which system prompt sections and tool subsets
/// are exposed to the model (inspired by DeepSeek Harness official bundles).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum HarnessProfile {
    #[default]
    Full,
    Assistant,
    GuiMinimal,
    Lspilot,
    Kvm,
    Dev,
}

impl HarnessProfile {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "full" | "all" | "default" => Some(Self::Full),
            "assistant" | "chat" | "daily" | "lite" => Some(Self::Assistant),
            "gui_minimal" | "gui-minimal" | "gui" | "minimal" => Some(Self::GuiMinimal),
            "lspilot" | "pilot" | "re" | "hook" => Some(Self::Lspilot),
            "kvm" | "usb_kvm" | "hid" => Some(Self::Kvm),
            "dev" | "studio" | "android_dev" => Some(Self::Dev),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Assistant => "assistant",
            Self::GuiMinimal => "gui_minimal",
            Self::Lspilot => "lspilot",
            Self::Kvm => "kvm",
            Self::Dev => "dev",
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Full => "全能模式 (Full)",
            Self::Assistant => "日常助手 (Assistant)",
            Self::GuiMinimal => "轻量日常 GUI",
            Self::Lspilot => "LSPilot 逆向与 Hook",
            Self::Kvm => "L3 物理 AI KVM",
            Self::Dev => "端上 App / 模块开发",
        }
    }

    /// Whether this profile skips initial screen observation on startup unless forced.
    pub fn prefers_lazy_observe(&self) -> bool {
        matches!(self, Self::Assistant)
    }

    /// Whether native web search & fetch tools are exposed.
    pub fn include_web_tools(&self) -> bool {
        matches!(
            self,
            Self::Full | Self::Assistant | Self::Dev | Self::Lspilot
        )
    }

    /// Whether read-only structured personal data tools (calendar, contacts, local_docs) are exposed.
    pub fn include_personal_data(&self) -> bool {
        matches!(self, Self::Full | Self::Assistant)
    }

    /// Whether generic Root `shell` and hardware/forensics probes are included.
    pub fn include_root_shell(&self, cfg_shell: bool) -> bool {
        cfg_shell && matches!(self, Self::Full | Self::Lspilot | Self::Dev)
    }

    /// Whether KernelSU module creation/management and GitHub release tools are included.
    pub fn include_ksu(&self, cfg_shell: bool) -> bool {
        cfg_shell && matches!(self, Self::Full | Self::Lspilot)
    }

    /// Whether clipboard read/write tools are included.
    pub fn include_clipboard(&self, cfg_shell: bool) -> bool {
        cfg_shell && matches!(self, Self::Full | Self::Kvm | Self::Lspilot | Self::Dev)
    }

    /// Whether notification reading is included.
    pub fn include_notifications(&self, cfg_shell: bool) -> bool {
        cfg_shell && matches!(self, Self::Full | Self::Lspilot)
    }

    /// Whether L3 Physical AI KVM tools are included.
    pub fn include_kvm(&self, cfg_shell: bool) -> bool {
        cfg_shell && matches!(self, Self::Full | Self::Kvm)
    }

    /// Whether LSPilot static DEX analysis, rules, scripts, and logs tools are included.
    pub fn include_lspilot(&self, cfg_shell: bool) -> bool {
        cfg_shell && matches!(self, Self::Full | Self::Lspilot)
    }

    /// Whether full on-device zero-Gradle Android APK builder studio tools are included.
    pub fn include_dev_studio(&self, cfg_dev: bool) -> bool {
        cfg_dev && matches!(self, Self::Full | Self::Dev)
    }

    /// Whether read-only `dev_inspect_app` and `dev_read_logcat` helpers are included.
    pub fn include_dev_inspect_and_logcat(&self, cfg_shell: bool, cfg_dev: bool) -> bool {
        match self {
            Self::Full | Self::Dev => cfg_dev,
            Self::Lspilot => cfg_shell || cfg_dev,
            Self::Assistant | Self::GuiMinimal | Self::Kvm => false,
        }
    }

    /// Whether `pilot_deploy_script` single-DEX hot deployment is included.
    pub fn include_pilot_deploy(&self, cfg_shell: bool, cfg_dev: bool) -> bool {
        (cfg_shell || cfg_dev) && matches!(self, Self::Full | Self::Lspilot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_profile_aliases_and_scopes_capabilities() {
        assert_eq!(HarnessProfile::parse("full"), Some(HarnessProfile::Full));
        assert_eq!(HarnessProfile::parse("assistant"), Some(HarnessProfile::Assistant));
        assert_eq!(HarnessProfile::parse("chat"), Some(HarnessProfile::Assistant));
        assert_eq!(HarnessProfile::parse("GUI"), Some(HarnessProfile::GuiMinimal));
        assert_eq!(
            HarnessProfile::parse("gui-minimal"),
            Some(HarnessProfile::GuiMinimal)
        );
        assert_eq!(HarnessProfile::parse("pilot"), Some(HarnessProfile::Lspilot));
        assert_eq!(HarnessProfile::parse("kvm"), Some(HarnessProfile::Kvm));
        assert_eq!(HarnessProfile::parse("studio"), Some(HarnessProfile::Dev));
        assert_eq!(HarnessProfile::parse("unknown"), None);

        let asst = HarnessProfile::Assistant;
        assert!(asst.prefers_lazy_observe());
        assert!(asst.include_personal_data());
        assert!(!asst.include_root_shell(true));
        assert!(!asst.include_kvm(true));
        assert!(!asst.include_lspilot(true));
        assert!(!asst.include_dev_studio(true));
        assert!(!asst.include_dev_inspect_and_logcat(true, true));

        let gui = HarnessProfile::GuiMinimal;
        assert!(!gui.include_personal_data());
        assert!(!gui.include_root_shell(true));
        assert!(!gui.include_kvm(true));
        assert!(!gui.include_lspilot(true));
        assert!(!gui.include_dev_studio(true));

        let kvm = HarnessProfile::Kvm;
        assert!(kvm.include_kvm(true));
        assert!(kvm.include_clipboard(true));
        assert!(!kvm.include_lspilot(true));
        assert!(!kvm.include_dev_studio(true));

        let pilot = HarnessProfile::Lspilot;
        assert!(pilot.include_lspilot(true));
        assert!(pilot.include_pilot_deploy(true, false));
        assert!(pilot.include_dev_inspect_and_logcat(true, false));
        assert!(!pilot.include_dev_studio(true));
        assert!(!pilot.include_kvm(true));

        let dev = HarnessProfile::Dev;
        assert!(dev.include_dev_studio(true));
        assert!(dev.include_root_shell(true));
        assert!(!dev.include_kvm(true));
        assert!(!dev.include_lspilot(true));
    }
}
}
mod events {
use crate::agent::ModelRole;
use chrono::{DateTime, Utc};
use mh_android::{ActionCard, GuiAction, TodoItem};
use mh_model::{TokenUsage, ToolCall};
use mh_policy::{PolicyMode, RiskLevel};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SessionStatus {
    Running,
    Completed,
    Failed,
    Cancelled,
    MaxStepsReached,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimestampedEvent {
    pub ts: DateTime<Utc>,
    pub session_id: String,
    #[serde(flatten)]
    pub event: HarnessEvent,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HarnessEvent {
    SessionStarted {
        task: String,
        model: String,
        mode: PolicyMode,
    },
    TurnStarted {
        turn_index: u32,
        task: String,
    },
    UserSteered {
        step: u32,
        text: String,
    },
    StepObserved {
        step: u32,
        foreground_package: String,
        foreground_activity: String,
        node_count: usize,
        state_hash: String,
        capture_ms: u64,
        ui_text: String,
        screenshot_file: Option<String>,
    },
    /// Transient streaming chunk from the LLM (broadcast live over SSE/WS, not persisted to JSONL).
    ModelDelta {
        step: u32,
        #[serde(skip_serializing_if = "Option::is_none")]
        reasoning_delta: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        content_delta: Option<String>,
    },
    ModelResponded {
        step: u32,
        content: Option<String>,
        reasoning: Option<String>,
        tool_calls: Vec<ToolCall>,
        usage: TokenUsage,
        latency_ms: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model_role: Option<ModelRole>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        route_reason: Option<String>,
    },
    RetryNotice {
        step: u32,
        attempt: u32,
        reason: String,
        wait_ms: u64,
    },
    ContextCompacted {
        step: u32,
        compacted_messages: usize,
        saved_chars: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        compaction_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        strategy: Option<String>,
    },
    OutputSpilled {
        step: u32,
        tool_name: String,
        spill_id: String,
        total_chars: usize,
        total_lines: usize,
        inline_chars: usize,
    },
    MemoryUpdated {
        action: String, // "saved" | "deleted"
        memory_id: String,
        category: String,
        key: String,
    },
    SessionForked {
        parent_session_id: String,
        forked_from_step: u32,
    },
    ApprovalRequested {
        request_id: String,
        step: u32,
        kind: String, // "policy" | "ask_user"
        action: GuiAction,
        reason: String,
        risk: Option<RiskLevel>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        options: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scope_key: Option<String>,
    },
    ApprovalResolved {
        request_id: String,
        approved: bool,
        note: Option<String>,
        #[serde(default)]
        allow_session_scope: bool,
    },
    /// Emitted immediately before a physical screen touch action so overlays can dodge/ghost out of the way.
    ActionStarting {
        step: u32,
        action: GuiAction,
        norm_point: Option<(u16, u16)>,
    },
    ActionExecuted {
        step: u32,
        action: GuiAction,
        ok: bool,
        output: String,
        duration_ms: u64,
    },
    StuckWarning {
        step: u32,
        identical_count: u32,
    },
    SkillActivated {
        step: u32,
        skill_id: String,
        skill_name: String,
    },
    SkillCultivated {
        skill_id: String,
        skill_name: String,
        version: u32,
        action: String, // "created" | "evolved" | "lesson_added"
    },
    TodoUpdated {
        step: u32,
        items: Vec<TodoItem>,
        completed: usize,
        total: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        active_title: Option<String>,
    },
    JobUpdated {
        job_id: String,
        kind: String,
        label: String,
        status: String,
        output_preview: String,
    },
    SubagentEvent {
        step: u32,
        subagent_session_id: String,
        status: String,
        model: String,
        profile: String,
        virtual_display: bool,
        summary: String,
    },
    SessionFinished {
        status: SessionStatus,
        summary: String,
        total_steps: u32,
        total_prompt_tokens: u64,
        total_cache_hit_tokens: u64,
        total_completion_tokens: u64,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        action_cards: Vec<ActionCard>,
    },
}

impl HarnessEvent {
    /// Streaming deltas and pre-touch notifications are transient live UI signals;
    /// skipping JSONL persistence keeps trajectories fast and compact.
    pub fn should_persist(&self) -> bool {
        !matches!(
            self,
            HarnessEvent::ModelDelta { .. } | HarnessEvent::ActionStarting { .. }
        )
    }
}
}
mod spill {
use anyhow::{anyhow, Context, Result};
use std::path::{Path, PathBuf};
use tokio::fs;

/// Summary returned when an oversized tool output is spilled to session disk storage.
#[derive(Debug, Clone)]
pub struct SpillSummary {
    pub spill_id: String,
    pub tool_name: String,
    pub total_chars: usize,
    pub total_lines: usize,
    pub inline_text: String,
}

/// Session-scoped spill storage inspired by `@deepseek-ai/dsh-spill`.
/// Keeps huge system/reverse-engineering/logcat outputs out of the main prompt
/// while letting the model query slices or search keywords on demand.
#[derive(Debug, Clone)]
pub struct SpillStore {
    root_dir: PathBuf,
}

impl SpillStore {
    pub fn new(root_dir: impl AsRef<Path>) -> Self {
        Self {
            root_dir: root_dir.as_ref().to_path_buf(),
        }
    }

    pub fn spills_dir(&self, session_id: &str) -> PathBuf {
        self.root_dir.join(sanitize_id(session_id)).join("spills")
    }

    /// Persist `raw_text` if its char count exceeds `max_inline_chars` (0 disables spilling).
    pub async fn maybe_spill(
        &self,
        session_id: &str,
        step: u32,
        seq: u32,
        tool_name: &str,
        raw_text: &str,
        max_inline_chars: usize,
    ) -> Result<Option<SpillSummary>> {
        if max_inline_chars == 0 {
            return Ok(None);
        }
        let total_chars = raw_text.chars().count();
        if total_chars <= max_inline_chars {
            return Ok(None);
        }

        let dir = self.spills_dir(session_id);
        fs::create_dir_all(&dir)
            .await
            .with_context(|| format!("failed to create spill dir {}", dir.display()))?;

        let spill_id = format!("spill_s{:03}_{:02}", step, seq);
        let path = dir.join(format!("{}.txt", spill_id));
        let tmp_path = dir.join(format!("{}.txt.tmp", spill_id));
        fs::write(&tmp_path, raw_text.as_bytes())
            .await
            .with_context(|| format!("failed to write spill temp {}", tmp_path.display()))?;
        fs::rename(&tmp_path, &path)
            .await
            .with_context(|| format!("failed to commit spill file {}", path.display()))?;

        let total_lines = raw_text.lines().count().max(1);
        let mut head_limit = (max_inline_chars * 3 / 5).clamp(400, 2600);
        let mut tail_limit = (max_inline_chars / 3).clamp(300, 1600);
        if head_limit + tail_limit >= total_chars {
            head_limit = total_chars / 2;
            tail_limit = total_chars / 3;
        }

        let head = take_head_chars(raw_text, head_limit);
        let tail = take_tail_chars(raw_text, tail_limit);
        let omitted = total_chars.saturating_sub(head.chars().count() + tail.chars().count());

        let inline_text = format!(
            "[Spilled Output: id={spill_id} | tool={tool_name} | {total_lines} lines | {total_chars} chars]\n\
Full output saved to session spill storage to keep context compact and protect KV prefix cache.\n\
Call `read_spilled_output(spill_id=\"{spill_id}\", query=\"...\", start_line=1, max_lines=120)` to inspect any section or search by keyword.\n\n\
--- HEAD PREVIEW ---\n\
{head}\n\n\
--- ... ({omitted} chars omitted) ... ---\n\n\
--- TAIL PREVIEW ---\n\
{tail}",
        );

        Ok(Some(SpillSummary {
            spill_id,
            tool_name: tool_name.to_string(),
            total_chars,
            total_lines,
            inline_text,
        }))
    }

    /// Read a line slice or perform a case-insensitive keyword search inside a spilled output file.
    pub async fn read_slice(
        &self,
        session_id: &str,
        spill_id: &str,
        query: Option<&str>,
        start_line: Option<usize>,
        max_lines: Option<usize>,
    ) -> Result<String> {
        let trimmed = spill_id.trim();
        let clean = sanitize_id(trimmed);
        if clean.is_empty() || clean != trimmed || trimmed.contains("..") {
            return Err(anyhow!("invalid spill_id '{}'", spill_id));
        }

        let path = self.spills_dir(session_id).join(format!("{}.txt", clean));
        let text = fs::read_to_string(&path)
            .await
            .with_context(|| format!("spilled output '{}' not found", clean))?;

        let all_lines: Vec<&str> = text.lines().collect();
        let total_lines = all_lines.len();
        let limit = max_lines.unwrap_or(120).clamp(1, 400);

        if let Some(q) = query.map(str::trim).filter(|s| !s.is_empty()) {
            let q_lower = q.to_lowercase();
            let mut total_matches = 0usize;
            let mut matched_lines = Vec::new();
            for (idx, line) in all_lines.iter().enumerate() {
                if line.to_lowercase().contains(&q_lower) {
                    total_matches += 1;
                    if matched_lines.len() < limit {
                        matched_lines.push(format!("L{}: {}", idx + 1, line));
                    }
                }
            }
            if matched_lines.is_empty() {
                return Ok(format!(
                    "[Spill Search: id={} | query=\"{}\" | 0 matches across {} lines]",
                    clean, q, total_lines
                ));
            }
            let shown = matched_lines.len();
            return Ok(format!(
                "[Spill Search: id={} | query=\"{}\" | showing {} of {} matches ({} total lines)]\n{}",
                clean,
                q,
                shown,
                total_matches,
                total_lines,
                matched_lines.join("\n")
            ));
        }

        if total_lines == 0 {
            return Ok(format!("[Spill Slice: id={} | empty file]", clean));
        }

        let start_1 = start_line.unwrap_or(1).max(1);
        let start_idx = start_1.saturating_sub(1);
        if start_idx >= total_lines {
            return Ok(format!(
                "[Spill Slice: id={} | requested start_line={} past EOF ({} total lines)]",
                clean, start_1, total_lines
            ));
        }

        let end_idx = (start_idx + limit).min(total_lines);
        let body: String = all_lines[start_idx..end_idx]
            .iter()
            .enumerate()
            .map(|(offset, line)| format!("L{}: {}", start_idx + offset + 1, line))
            .collect::<Vec<_>>()
            .join("\n");

        Ok(format!(
            "[Spill Slice: id={} | lines {}..{} of {}]\n{}",
            clean,
            start_idx + 1,
            end_idx,
            total_lines,
            body
        ))
    }

    /// Copy spilled outputs when forking a session so the forked branch keeps spill access.
    pub async fn copy_spills_to_session(
        &self,
        src_session_id: &str,
        dst_session_id: &str,
    ) -> Result<usize> {
        let src_dir = self.spills_dir(src_session_id);
        if !src_dir.exists() {
            return Ok(0);
        }
        let dst_dir = self.spills_dir(dst_session_id);
        let mut copied = 0usize;
        let mut rd = fs::read_dir(&src_dir).await?;
        while let Some(entry) = rd.next_entry().await? {
            if !entry.file_type().await?.is_file() {
                continue;
            }
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            if !name_str.ends_with(".txt") {
                continue;
            }
            if copied == 0 {
                fs::create_dir_all(&dst_dir).await?;
            }
            let bytes = fs::read(entry.path()).await?;
            fs::write(dst_dir.join(&name), bytes).await?;
            copied += 1;
        }
        Ok(copied)
    }
}

/// Find the largest valid UTF-8 char boundary at or below `max_bytes`.
pub fn floor_char_boundary(s: &str, max_bytes: usize) -> usize {
    if max_bytes >= s.len() {
        return s.len();
    }
    let mut idx = max_bytes;
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

pub fn take_head_chars(s: &str, max_chars: usize) -> &str {
    if max_chars == 0 {
        return "";
    }
    match s.char_indices().nth(max_chars) {
        Some((byte_idx, _)) => &s[..byte_idx],
        None => s,
    }
}

pub fn take_tail_chars(s: &str, max_chars: usize) -> &str {
    if max_chars == 0 {
        return "";
    }
    let total = s.chars().count();
    if total <= max_chars {
        return s;
    }
    let skip = total - max_chars;
    match s.char_indices().nth(skip) {
        Some((byte_idx, _)) => &s[byte_idx..],
        None => s,
    }
}

fn sanitize_id(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[tokio::test]
    async fn spills_utf8_content_and_reads_slices_and_queries() {
        let tmp = std::env::temp_dir().join(format!("mh_spill_test_{}", Uuid::new_v4()));
        let store = SpillStore::new(&tmp);
        let sid = "sess_1";

        let mut big = String::new();
        for i in 1..=250 {
            big.push_str(&format!(
                "第{}行: com.demo.Class{} method_{} token_check_结果={}\n",
                i,
                i,
                i,
                if i == 137 { "TARGET_SECRET_XREF" } else { "ok" }
            ));
        }

        let summary = store
            .maybe_spill(sid, 4, 0, "pilot_analyze_apk", &big, 1500)
            .await
            .unwrap()
            .expect("should spill oversized text");
        assert_eq!(summary.spill_id, "spill_s004_00");
        assert_eq!(summary.total_lines, 250);
        assert!(summary.inline_text.contains("--- HEAD PREVIEW ---"));
        assert!(summary.inline_text.contains("--- TAIL PREVIEW ---"));
        assert!(summary.inline_text.contains("read_spilled_output"));

        let slice = store
            .read_slice(sid, &summary.spill_id, None, Some(135), Some(5))
            .await
            .unwrap();
        assert!(slice.contains("lines 135..139 of 250"));
        assert!(slice.contains("L137:"));
        assert!(slice.contains("TARGET_SECRET_XREF"));

        let search = store
            .read_slice(sid, &summary.spill_id, Some("target_secret_xref"), None, None)
            .await
            .unwrap();
        assert!(search.contains("showing 1 of 1 matches"));
        assert!(search.contains("L137:"));

        assert!(store
            .read_slice(sid, "../secrets", None, None, None)
            .await
            .is_err());

        let copied = store.copy_spills_to_session(sid, "sess_forked").await.unwrap();
        assert_eq!(copied, 1);
        let forked_search = store
            .read_slice("sess_forked", &summary.spill_id, Some("TARGET_SECRET"), None, None)
            .await
            .unwrap();
        assert!(forked_search.contains("L137:"));

        let small = store
            .maybe_spill(sid, 5, 0, "shell", "short output", 1500)
            .await
            .unwrap();
        assert!(small.is_none());

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
}
mod trajectory {
use crate::events::{HarnessEvent, SessionStatus, TimestampedEvent};
use crate::profile::HarnessProfile;
use crate::spill::SpillStore;
use anyhow::{anyhow, Context, Result};
use chrono::{DateTime, Utc};
use mh_model::{sanitize_tool_call_history, ChatMessage};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tokio::fs::{self, OpenOptions};
use tokio::io::AsyncWriteExt;
use uuid::Uuid;

fn default_turns() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionMeta {
    pub session_id: String,
    pub task: String,
    pub model: String,
    pub status: SessionStatus,
    pub summary: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    #[serde(default = "default_turns")]
    pub turns: u32,
    pub total_steps: u32,
    pub total_prompt_tokens: u64,
    pub total_cache_hit_tokens: u64,
    pub total_completion_tokens: u64,
    #[serde(default)]
    pub profile: HarnessProfile,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_session_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forked_from_step: Option<u32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub role_call_counts: BTreeMap<String, u32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub model_call_counts: BTreeMap<String, u32>,
}

/// Persisted conversation checkpoint for multi-turn follow-up chat & crash recovery.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversationState {
    pub session_id: String,
    pub turns: u32,
    pub total_steps: u32,
    pub total_prompt_tokens: u64,
    pub total_cache_hit_tokens: u64,
    pub total_completion_tokens: u64,
    pub messages: Vec<ChatMessage>,
}

/// Append-only per-step snapshot enabling deterministic `session/fork` branching.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StepCheckpoint {
    pub step: u32,
    pub turn: u32,
    pub saved_at: DateTime<Utc>,
    pub messages: Vec<ChatMessage>,
}

/// Offline trajectory audit & benchmark summary (Eval Harness primitive).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrajectoryAudit {
    pub session_id: String,
    pub status: SessionStatus,
    pub total_steps: u32,
    pub observations: usize,
    pub avg_capture_ms: u64,
    pub model_calls: usize,
    pub avg_model_latency_ms: u64,
    pub failed_actions: usize,
    pub stuck_warnings: usize,
    pub total_prompt_tokens: u64,
    pub total_cache_hit_tokens: u64,
    pub cache_hit_percent: f64,
    pub total_completion_tokens: u64,
    #[serde(default)]
    pub compactions: usize,
    #[serde(default)]
    pub spilled_outputs: usize,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub role_call_counts: BTreeMap<String, usize>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub model_call_counts: BTreeMap<String, usize>,
}

/// Append-only JSONL trajectory recorder with atomic metadata, checkpoints, and retention governance.
#[derive(Debug, Clone)]
pub struct TrajectoryStore {
    root_dir: PathBuf,
}

impl TrajectoryStore {
    pub fn new(root_dir: impl AsRef<Path>) -> Self {
        Self {
            root_dir: root_dir.as_ref().to_path_buf(),
        }
    }

    pub fn root_dir(&self) -> &Path {
        &self.root_dir
    }

    pub fn session_dir(&self, session_id: &str) -> PathBuf {
        self.root_dir.join(sanitize_id(session_id))
    }

    pub async fn init_session(&self, meta: &SessionMeta) -> Result<()> {
        let dir = self.session_dir(&meta.session_id);
        fs::create_dir_all(&dir)
            .await
            .with_context(|| format!("failed to create trajectory dir {}", dir.display()))?;
        self.write_meta(meta).await
    }

    /// Atomic write via temp file + rename so crashes never corrupt `meta.json`.
    pub async fn write_meta(&self, meta: &SessionMeta) -> Result<()> {
        let dir = self.session_dir(&meta.session_id);
        fs::create_dir_all(&dir).await?;
        let tmp_path = dir.join("meta.json.tmp");
        let path = dir.join("meta.json");
        let data = serde_json::to_vec_pretty(meta)?;
        fs::write(&tmp_path, data)
            .await
            .with_context(|| format!("failed to write {}", tmp_path.display()))?;
        fs::rename(&tmp_path, &path)
            .await
            .with_context(|| format!("failed to commit {}", path.display()))
    }

    pub async fn read_meta(&self, session_id: &str) -> Result<SessionMeta> {
        let path = self.session_dir(session_id).join("meta.json");
        let bytes = fs::read(&path)
            .await
            .with_context(|| format!("failed to read {}", path.display()))?;
        serde_json::from_slice(&bytes)
            .with_context(|| format!("failed to parse {}", path.display()))
    }

    pub async fn save_conversation_state(&self, state: &ConversationState) -> Result<()> {
        let dir = self.session_dir(&state.session_id);
        fs::create_dir_all(&dir).await?;
        let tmp_path = dir.join("state.json.tmp");
        let path = dir.join("state.json");
        let data = serde_json::to_vec(state)?;
        fs::write(&tmp_path, data).await?;
        fs::rename(&tmp_path, &path).await?;
        Ok(())
    }

    pub async fn load_conversation_state(&self, session_id: &str) -> Result<ConversationState> {
        let path = self.session_dir(session_id).join("state.json");
        let bytes = fs::read(&path)
            .await
            .with_context(|| format!("conversation checkpoint not found for {}", session_id))?;
        serde_json::from_slice(&bytes)
            .with_context(|| format!("failed to parse conversation state for {}", session_id))
    }

    pub async fn append_event(&self, ev: &TimestampedEvent) -> Result<()> {
        if !ev.event.should_persist() {
            return Ok(());
        }
        let dir = self.session_dir(&ev.session_id);
        fs::create_dir_all(&dir).await?;
        let path = dir.join("events.jsonl");
        let mut line = serde_json::to_string(ev)?;
        line.push('\n');

        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .await
            .with_context(|| format!("failed to open {}", path.display()))?;
        file.write_all(line.as_bytes()).await?;
        Ok(())
    }

    pub async fn append_step_checkpoint(
        &self,
        session_id: &str,
        cp: &StepCheckpoint,
    ) -> Result<()> {
        let dir = self.session_dir(session_id);
        fs::create_dir_all(&dir).await?;
        let path = dir.join("checkpoints.jsonl");
        let mut line = serde_json::to_string(cp)?;
        line.push('\n');

        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .await
            .with_context(|| format!("failed to open {}", path.display()))?;
        file.write_all(line.as_bytes()).await?;
        Ok(())
    }

    pub async fn load_step_checkpoints(&self, session_id: &str) -> Result<Vec<StepCheckpoint>> {
        let path = self.session_dir(session_id).join("checkpoints.jsonl");
        if !path.exists() {
            return Ok(Vec::new());
        }
        let text = fs::read_to_string(&path).await?;
        let mut out = Vec::new();
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Ok(cp) = serde_json::from_str::<StepCheckpoint>(trimmed) {
                out.push(cp);
            }
        }
        Ok(out)
    }

    pub async fn list_checkpoint_steps(&self, session_id: &str) -> Result<Vec<u32>> {
        let cps = self.load_step_checkpoints(session_id).await?;
        let mut steps: Vec<u32> = cps.into_iter().map(|c| c.step).collect();
        steps.sort_unstable();
        steps.dedup();
        Ok(steps)
    }

    /// Fork an existing trajectory session from a recorded step checkpoint (or latest state),
    /// copying session spills so the new branch can be continued independently.
    pub async fn fork_session(
        &self,
        source_session_id: &str,
        at_step: Option<u32>,
    ) -> Result<SessionMeta> {
        let source_meta = self.read_meta(source_session_id).await?;
        let checkpoints = self.load_step_checkpoints(source_session_id).await?;

        let (resolved_step, turns, raw_messages) = if let Some(target_step) = at_step {
            let chosen = checkpoints
                .iter()
                .rev()
                .find(|cp| cp.step <= target_step)
                .ok_or_else(|| {
                    anyhow!(
                        "no checkpoint at or before step {} found for session '{}'",
                        target_step,
                        source_session_id
                    )
                })?;
            (chosen.step, chosen.turn, chosen.messages.clone())
        } else if let Ok(state) = self.load_conversation_state(source_session_id).await {
            (state.total_steps, state.turns, state.messages)
        } else if let Some(last) = checkpoints.last() {
            (last.step, last.turn, last.messages.clone())
        } else {
            return Err(anyhow!(
                "session '{}' has neither conversation state nor step checkpoints to fork",
                source_session_id
            ));
        };

        let messages = sanitize_tool_call_history(&raw_messages);
        let now = Utc::now();
        let new_sid = format!(
            "{}_{}",
            now.format("%Y%m%d_%H%M%S"),
            &Uuid::new_v4().to_string()[..8]
        );
        let new_meta = SessionMeta {
            session_id: new_sid.clone(),
            task: format!("{} [fork@step {}]", source_meta.task, resolved_step),
            model: source_meta.model.clone(),
            status: SessionStatus::Completed,
            summary: format!(
                "Forked from {} at step {}",
                source_meta.session_id, resolved_step
            ),
            created_at: now,
            updated_at: now,
            turns,
            total_steps: resolved_step,
            total_prompt_tokens: 0,
            total_cache_hit_tokens: 0,
            total_completion_tokens: 0,
            profile: source_meta.profile,
            parent_session_id: Some(source_meta.session_id.clone()),
            forked_from_step: Some(resolved_step),
            role_call_counts: BTreeMap::new(),
            model_call_counts: BTreeMap::new(),
        };

        self.init_session(&new_meta).await?;
        self.save_conversation_state(&ConversationState {
            session_id: new_sid.clone(),
            turns,
            total_steps: resolved_step,
            total_prompt_tokens: 0,
            total_cache_hit_tokens: 0,
            total_completion_tokens: 0,
            messages,
        })
        .await?;

        let _ = SpillStore::new(&self.root_dir)
            .copy_spills_to_session(&source_meta.session_id, &new_sid)
            .await;

        self.append_event(&Self::make_event(
            &new_sid,
            HarnessEvent::SessionForked {
                parent_session_id: source_meta.session_id,
                forked_from_step: resolved_step,
            },
        ))
        .await?;

        Ok(new_meta)
    }

    pub async fn save_screenshot(
        &self,
        session_id: &str,
        step: u32,
        png_bytes: &[u8],
    ) -> Result<String> {
        self.save_screenshot_ext(session_id, step, 0, png_bytes, "image/png")
            .await
    }

    pub async fn save_screenshot_ext(
        &self,
        session_id: &str,
        step: u32,
        sub_idx: u32,
        bytes: &[u8],
        mime: &str,
    ) -> Result<String> {
        let ext = if mime.contains("jpeg") || mime.contains("jpg") {
            "jpg"
        } else {
            "png"
        };
        let file_name = if sub_idx == 0 {
            format!("step_{:03}.{}", step, ext)
        } else {
            format!("step_{:03}_{:02}.{}", step, sub_idx, ext)
        };
        let path = self.session_dir(session_id).join(&file_name);
        fs::write(&path, bytes)
            .await
            .with_context(|| format!("failed to save screenshot {}", path.display()))?;
        Ok(file_name)
    }

    pub async fn read_screenshot(
        &self,
        session_id: &str,
        file_name: &str,
    ) -> Result<(Vec<u8>, &'static str)> {
        let safe_file = Path::new(file_name)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("invalid");
        let path = self.session_dir(session_id).join(safe_file);
        let bytes = fs::read(&path)
            .await
            .with_context(|| format!("screenshot not found: {}", path.display()))?;
        let mime = if safe_file.ends_with(".jpg") || safe_file.ends_with(".jpeg") {
            "image/jpeg"
        } else {
            "image/png"
        };
        Ok((bytes, mime))
    }

    pub async fn delete_session(&self, session_id: &str) -> Result<bool> {
        let clean = sanitize_id(session_id);
        if clean.is_empty() {
            return Ok(false);
        }
        let dir = self.root_dir.join(clean);
        if !dir.exists() {
            return Ok(false);
        }
        fs::remove_dir_all(&dir)
            .await
            .with_context(|| format!("failed to delete session dir {}", dir.display()))?;
        Ok(true)
    }

    /// Enforce disk & session-count retention policy (keeps newest sessions first).
    pub async fn prune_sessions(
        &self,
        max_sessions: usize,
        max_total_bytes: u64,
    ) -> Result<(usize, u64)> {
        let sessions = self.list_sessions().await?;
        let mut deleted = 0usize;
        let mut freed = 0u64;
        let mut running_bytes = 0u64;

        for (idx, meta) in sessions.iter().enumerate() {
            let dir = self.session_dir(&meta.session_id);
            let dir_size = compute_dir_size(&dir).await;
            let over_count = max_sessions > 0 && idx >= max_sessions;
            let over_bytes = max_total_bytes > 0 && (running_bytes + dir_size > max_total_bytes) && idx > 0;
            if over_count || over_bytes {
                if fs::remove_dir_all(&dir).await.is_ok() {
                    deleted += 1;
                    freed += dir_size;
                }
            } else {
                running_bytes += dir_size;
            }
        }
        Ok((deleted, freed))
    }

    pub async fn list_sessions(&self) -> Result<Vec<SessionMeta>> {
        if !self.root_dir.exists() {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        let mut rd = fs::read_dir(&self.root_dir).await?;
        while let Some(entry) = rd.next_entry().await? {
            if !entry.file_type().await?.is_dir() {
                continue;
            }
            let meta_path = entry.path().join("meta.json");
            if let Ok(bytes) = fs::read(&meta_path).await {
                if let Ok(meta) = serde_json::from_slice::<SessionMeta>(&bytes) {
                    out.push(meta);
                }
            }
        }
        out.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        Ok(out)
    }

    pub async fn load_events(&self, session_id: &str) -> Result<Vec<TimestampedEvent>> {
        let path = self.session_dir(session_id).join("events.jsonl");
        if !path.exists() {
            return Ok(Vec::new());
        }
        let text = fs::read_to_string(&path).await?;
        let mut events = Vec::new();
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Ok(ev) = serde_json::from_str::<TimestampedEvent>(trimmed) {
                events.push(ev);
            }
        }
        Ok(events)
    }

    /// Compute structured eval/benchmark statistics for a recorded trajectory.
    pub async fn audit_session(&self, session_id: &str) -> Result<TrajectoryAudit> {
        let meta = self.read_meta(session_id).await?;
        let events = self.load_events(session_id).await?;

        let mut observations = 0usize;
        let mut capture_sum = 0u64;
        let mut model_calls = 0usize;
        let mut model_latency_sum = 0u64;
        let mut failed_actions = 0usize;
        let mut stuck_warnings = 0usize;
        let mut compactions = 0usize;
        let mut spilled_outputs = 0usize;
        let mut role_call_counts: BTreeMap<String, usize> = BTreeMap::new();
        let mut model_call_counts: BTreeMap<String, usize> = BTreeMap::new();

        for ev in &events {
            match &ev.event {
                HarnessEvent::StepObserved { capture_ms, .. } => {
                    observations += 1;
                    capture_sum += *capture_ms;
                }
                HarnessEvent::ModelResponded {
                    latency_ms,
                    model,
                    model_role,
                    ..
                } => {
                    model_calls += 1;
                    model_latency_sum += *latency_ms;
                    if let Some(role) = model_role {
                        *role_call_counts.entry(role.as_str().to_string()).or_insert(0) += 1;
                    }
                    if let Some(m) = model.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                        *model_call_counts.entry(m.to_string()).or_insert(0) += 1;
                    }
                }
                HarnessEvent::ActionExecuted { ok, .. } if !*ok => {
                    failed_actions += 1;
                }
                HarnessEvent::StuckWarning { .. } => {
                    stuck_warnings += 1;
                }
                HarnessEvent::ContextCompacted { .. } => {
                    compactions += 1;
                }
                HarnessEvent::OutputSpilled { .. } => {
                    spilled_outputs += 1;
                }
                _ => {}
            }
        }

        let cache_hit_percent = if meta.total_prompt_tokens > 0 {
            (meta.total_cache_hit_tokens as f64 / meta.total_prompt_tokens as f64) * 100.0
        } else {
            0.0
        };

        Ok(TrajectoryAudit {
            session_id: meta.session_id,
            status: meta.status,
            total_steps: meta.total_steps,
            observations,
            avg_capture_ms: if observations > 0 {
                capture_sum / observations as u64
            } else {
                0
            },
            model_calls,
            avg_model_latency_ms: if model_calls > 0 {
                model_latency_sum / model_calls as u64
            } else {
                0
            },
            failed_actions,
            stuck_warnings,
            total_prompt_tokens: meta.total_prompt_tokens,
            total_cache_hit_tokens: meta.total_cache_hit_tokens,
            cache_hit_percent,
            total_completion_tokens: meta.total_completion_tokens,
            compactions,
            spilled_outputs,
            role_call_counts,
            model_call_counts,
        })
    }

    pub fn make_event(session_id: &str, event: HarnessEvent) -> TimestampedEvent {
        TimestampedEvent {
            ts: Utc::now(),
            session_id: session_id.to_string(),
            event,
        }
    }
}

async fn compute_dir_size(dir: &Path) -> u64 {
    let mut total = 0u64;
    let Ok(mut rd) = fs::read_dir(dir).await else {
        return 0;
    };
    while let Ok(Some(entry)) = rd.next_entry().await {
        if let Ok(meta) = entry.metadata().await {
            if meta.is_file() {
                total += meta.len();
            } else if meta.is_dir() {
                if let Ok(mut sub) = fs::read_dir(entry.path()).await {
                    while let Ok(Some(sub_entry)) = sub.next_entry().await {
                        if let Ok(sub_meta) = sub_entry.metadata().await {
                            if sub_meta.is_file() {
                                total += sub_meta.len();
                            }
                        }
                    }
                }
            }
        }
    }
    total
}

fn sanitize_id(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn records_step_checkpoints_and_forks_with_spills() {
        let tmp = std::env::temp_dir().join(format!("mh_traj_fork_{}", Uuid::new_v4()));
        let store = TrajectoryStore::new(&tmp);
        let sid = "20261203_000001_src1";
        let now = Utc::now();

        store
            .init_session(&SessionMeta {
                session_id: sid.into(),
                task: "逆向调试某 App".into(),
                model: "deepseek-flash".into(),
                status: SessionStatus::Completed,
                summary: "done".into(),
                created_at: now,
                updated_at: now,
                turns: 1,
                total_steps: 3,
                total_prompt_tokens: 100,
                total_cache_hit_tokens: 90,
                total_completion_tokens: 20,
                profile: HarnessProfile::Lspilot,
                parent_session_id: None,
                forked_from_step: None,
                role_call_counts: BTreeMap::new(),
                model_call_counts: BTreeMap::new(),
            })
            .await
            .unwrap();

        let spills = SpillStore::new(&tmp);
        let big = "line\n".repeat(400);
        let sp = spills
            .maybe_spill(sid, 1, 0, "pilot_analyze_apk", &big, 200)
            .await
            .unwrap()
            .unwrap();

        for step in 1..=3 {
            store
                .append_step_checkpoint(
                    sid,
                    &StepCheckpoint {
                        step,
                        turn: 1,
                        saved_at: Utc::now(),
                        messages: vec![
                            ChatMessage::system("sys"),
                            ChatMessage::user(format!("step {}", step)),
                        ],
                    },
                )
                .await
                .unwrap();
        }

        assert_eq!(store.list_checkpoint_steps(sid).await.unwrap(), vec![1, 2, 3]);

        let forked = store.fork_session(sid, Some(2)).await.unwrap();
        assert_eq!(forked.parent_session_id.as_deref(), Some(sid));
        assert_eq!(forked.forked_from_step, Some(2));
        assert_eq!(forked.profile, HarnessProfile::Lspilot);
        assert_eq!(forked.total_steps, 2);

        let forked_state = store
            .load_conversation_state(&forked.session_id)
            .await
            .unwrap();
        assert_eq!(forked_state.total_steps, 2);
        assert_eq!(
            forked_state.messages[1].content.as_ref().unwrap().as_text(),
            Some("step 2")
        );

        let slice = spills
            .read_slice(&forked.session_id, &sp.spill_id, None, Some(1), Some(3))
            .await
            .unwrap();
        assert!(slice.contains("L1: line"));

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
}
mod conversation_edit {
// Round-boundary editing keeps assistant tool calls paired with their results.
// Rewind/delete affect conversation state only, never device-side effects.
use crate::events::{HarnessEvent, SessionStatus, TimestampedEvent};
use crate::trajectory::{ConversationState, SessionMeta, StepCheckpoint, TrajectoryStore};
use anyhow::{anyhow, ensure, Result};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::path::Path;
use tokio::fs;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct TurnRecord {
    turn: u32,
    task: String,
    start_event_count: usize,
    end_event_count: usize,
    before: ConversationState,
    after: Option<ConversationState>,
}

async fn atomic_json(path: &Path, value: &impl Serialize) -> Result<()> {
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_vec(value)?).await?;
    fs::rename(tmp, path).await?;
    Ok(())
}

async fn atomic_lines<T: Serialize>(path: &Path, values: &[T]) -> Result<()> {
    let mut bytes = Vec::new();
    for value in values {
        serde_json::to_writer(&mut bytes, value)?;
        bytes.push(b'\n');
    }
    let tmp = path.with_extension("jsonl.tmp");
    fs::write(&tmp, bytes).await?;
    fs::rename(tmp, path).await?;
    Ok(())
}

fn boundary_state(sid: &str, turns: u32, total_steps: u32, messages: Vec<mh_model::ChatMessage>,
    events: &[TimestampedEvent]) -> ConversationState {
    let mut state = ConversationState { session_id: sid.into(), turns, total_steps,
        total_prompt_tokens: 0, total_cache_hit_tokens: 0, total_completion_tokens: 0, messages };
    for ev in events.iter().rev() {
        if let HarnessEvent::SessionFinished { total_prompt_tokens, total_cache_hit_tokens,
            total_completion_tokens, .. } = &ev.event {
            state.total_prompt_tokens = *total_prompt_tokens;
            state.total_cache_hit_tokens = *total_cache_hit_tokens;
            state.total_completion_tokens = *total_completion_tokens;
            break;
        }
    }
    state
}

impl TrajectoryStore {
    async fn read_turn_record(&self, sid: &str, turn: u32) -> Result<TurnRecord> {
        ensure!(turn > 0, "turn must be positive");
        let path = self.session_dir(sid).join("turns").join(format!("{:08}.json", turn));
        match fs::read(path).await {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                self.reconstruct_legacy_turn(sid, turn).await
            }
            Err(err) => Err(err.into()),
        }
    }

    // Upgrade old histories lazily using exact persisted step snapshots, never text heuristics.
    async fn reconstruct_legacy_turn(&self, sid: &str, turn: u32) -> Result<TurnRecord> {
        let meta = self.read_meta(sid).await?;
        ensure!(turn <= meta.turns, "turn not found");
        let events = self.load_events(sid).await?;
        let start = events.iter().position(|ev| matches!(&ev.event,
            HarnessEvent::SessionStarted { .. } if turn == 1)
            || matches!(&ev.event, HarnessEvent::TurnStarted { turn_index, .. } if *turn_index == turn))
            .ok_or_else(|| anyhow!("历史回合缺少起始事件，请从其他回合开分支"))?;
        let end = events.iter().enumerate().skip(start + 1).find(|(_, ev)| matches!(
            ev.event, HarnessEvent::SessionStarted { .. } | HarnessEvent::TurnStarted { .. }))
            .map(|(i, _)| i).unwrap_or(events.len());
        let task = match &events[start].event {
            HarnessEvent::SessionStarted { task, .. } | HarnessEvent::TurnStarted { task, .. } => task.clone(),
            _ => unreachable!(),
        };
        let cps = self.load_step_checkpoints(sid).await?;
        let latest = self.load_conversation_state(sid).await?;
        let before = if turn == 1 {
            let system = latest.messages.first().filter(|m| m.role == "system")
                .ok_or_else(|| anyhow!("history is missing the system message"))?.clone();
            boundary_state(sid, 0, 0, vec![system], &[])
        } else {
            let cp = cps.iter().rev().find(|cp| cp.turn == turn - 1)
                .ok_or_else(|| anyhow!("历史回合缺少上一轮检查点，保留原记录"))?;
            boundary_state(sid, turn - 1, cp.step, cp.messages.clone(), &events[..start])
        };
        let after = if turn == meta.turns {
            Some(latest)
        } else {
            cps.iter().rev().find(|cp| cp.turn == turn).map(|cp|
                boundary_state(sid, turn, cp.step, cp.messages.clone(), &events[..end]))
        };
        Ok(TurnRecord { turn, task, start_event_count: start, end_event_count: end, before, after })
    }

    pub async fn record_turn_start(&self, task: &str, before: ConversationState) -> Result<()> {
        let turn = before.turns + 1;
        let events = self.load_events(&before.session_id).await?;
        let start_event_count = events.iter().rposition(|ev| match &ev.event {
            HarnessEvent::SessionStarted { .. } => turn == 1,
            HarnessEvent::TurnStarted { turn_index, .. } => *turn_index == turn,
            _ => false,
        }).unwrap_or(events.len());
        let dir = self.session_dir(&before.session_id).join("turns");
        fs::create_dir_all(&dir).await?;
        atomic_json(&dir.join(format!("{:08}.json", turn)), &TurnRecord {
            turn, task: task.to_string(), start_event_count, end_event_count: 0,
            before, after: None,
        }).await
    }

    pub async fn record_turn_end(&self, after: &ConversationState) -> Result<()> {
        let mut record = self.read_turn_record(&after.session_id, after.turns).await?;
        record.end_event_count = self.load_events(&after.session_id).await?.len();
        record.after = Some(after.clone());
        atomic_json(&self.session_dir(&after.session_id).join("turns")
            .join(format!("{:08}.json", after.turns)), &record).await
    }

    /// Remove the selected round and every later round; return its user input for recall.
    /// Callers must exclude a running task for this session while this method executes.
    pub async fn rewind_turn(&self, sid: &str, turn: u32) -> Result<String> {
        let record = self.read_turn_record(sid, turn).await?;
        let mut meta = self.read_meta(sid).await?;
        let old_state = self.load_conversation_state(sid).await?;
        ensure!(turn <= meta.turns, "turn not found");
        let old_events = self.load_events(sid).await?;
        ensure!(record.start_event_count <= old_events.len(), "invalid turn event boundary");
        let old_cps = self.load_step_checkpoints(sid).await?;
        let retained_events = &old_events[..record.start_event_count];
        let retained_cps: Vec<StepCheckpoint> = old_cps.iter()
            .filter(|cp| cp.turn < turn).cloned().collect();
        let old_meta = meta.clone();
        let before = record.before;
        meta.turns = before.turns;
        if before.turns == 0 { meta.task.clear(); }
        meta.total_steps = before.total_steps;
        meta.total_prompt_tokens = before.total_prompt_tokens;
        meta.total_cache_hit_tokens = before.total_cache_hit_tokens;
        meta.total_completion_tokens = before.total_completion_tokens;
        meta.status = SessionStatus::Completed;
        meta.summary.clear();
        meta.role_call_counts.clear();
        meta.model_call_counts.clear();
        for ev in retained_events {
            match &ev.event {
                HarnessEvent::SessionFinished { status, summary, .. } => {
                    meta.status = *status;
                    meta.summary = summary.clone();
                }
                HarnessEvent::ModelResponded { model, model_role, .. } => {
                    if let Some(model) = model { *meta.model_call_counts.entry(model.clone()).or_insert(0) += 1; }
                    if let Some(role) = model_role { *meta.role_call_counts.entry(role.as_str().into()).or_insert(0) += 1; }
                }
                _ => {}
            }
        }
        meta.updated_at = Utc::now();
        let dir = self.session_dir(sid);
        // Prepare/read everything first. On an I/O failure restore the previous files.
        let result: Result<()> = async {
            self.save_conversation_state(&before).await?;
            atomic_lines(&dir.join("events.jsonl"), retained_events).await?;
            atomic_lines(&dir.join("checkpoints.jsonl"), &retained_cps).await?;
            self.write_meta(&meta).await?;
            Ok(())
        }.await;
        if let Err(err) = result {
            let _ = self.save_conversation_state(&old_state).await;
            let _ = atomic_lines(&dir.join("events.jsonl"), &old_events).await;
            let _ = atomic_lines(&dir.join("checkpoints.jsonl"), &old_cps).await;
            let _ = self.write_meta(&old_meta).await;
            return Err(err);
        }
        // Legacy sessions may not have a turns directory yet.
        fs::create_dir_all(dir.join("turns")).await?;
        let mut entries = fs::read_dir(dir.join("turns")).await?;
        while let Some(entry) = entries.next_entry().await? {
            if entry.file_name().to_string_lossy().trim_end_matches(".json")
                .parse::<u32>().is_ok_and(|t| t >= turn) {
                fs::remove_file(entry.path()).await?;
            }
        }
        Ok(record.task)
    }

    /// Branch after a completed round, preserving the source and visible history.
    pub async fn fork_turn(&self, sid: &str, turn: u32) -> Result<SessionMeta> {
        ensure!(turn <= self.read_meta(sid).await?.turns, "turn not found");
        let record = self.read_turn_record(sid, turn).await?;
        let mut after = record.after.ok_or_else(|| anyhow!("selected round is not finished"))?;
        let source_events = self.load_events(sid).await?;
        ensure!(record.end_event_count <= source_events.len(), "invalid turn event boundary");
        let fork = self.fork_session(sid, None).await?;
        let new_sid = fork.session_id.clone();
        let result: Result<SessionMeta> = async {
            let mut meta = fork;
            meta.turns = turn;
            meta.task = format!("{} [fork@turn {}]", self.read_meta(sid).await?.task, turn);
            meta.summary = format!("Forked from {} after turn {}", sid, turn);
            meta.total_steps = after.total_steps;
            meta.total_prompt_tokens = after.total_prompt_tokens;
            meta.total_cache_hit_tokens = after.total_cache_hit_tokens;
            meta.total_completion_tokens = after.total_completion_tokens;
            meta.forked_from_step = Some(after.total_steps);
            after.session_id = new_sid.clone();
            self.save_conversation_state(&after).await?;
            let mut events: Vec<TimestampedEvent> = source_events[..record.end_event_count].to_vec();
            for ev in &mut events { ev.session_id = new_sid.clone(); }
            events.push(Self::make_event(&new_sid, HarnessEvent::SessionForked {
                parent_session_id: sid.to_string(), forked_from_step: after.total_steps,
            }));
            atomic_lines(&self.session_dir(&new_sid).join("events.jsonl"), &events).await?;
            let cps: Vec<StepCheckpoint> = self.load_step_checkpoints(sid).await?
                .into_iter().filter(|cp| cp.turn <= turn).collect();
            atomic_lines(&self.session_dir(&new_sid).join("checkpoints.jsonl"), &cps).await?;
            let dest = self.session_dir(&new_sid).join("turns");
            fs::create_dir_all(&dest).await?;
            for t in 1..=turn {
                if let Ok(mut r) = self.read_turn_record(sid, t).await {
                    r.before.session_id = new_sid.clone();
                    if let Some(ref mut state) = r.after { state.session_id = new_sid.clone(); }
                    atomic_json(&dest.join(format!("{:08}.json", t)), &r).await?;
                }
            }
            // Replayed screenshot events keep their assets; spill files are copied by fork_session.
            let mut entries = fs::read_dir(self.session_dir(sid)).await?;
            while let Some(entry) = entries.next_entry().await? {
                let name = entry.file_name();
                let name_str = name.to_string_lossy();
                if entry.file_type().await?.is_file()
                    && (name_str.ends_with(".png") || name_str.ends_with(".jpg")) {
                    fs::copy(entry.path(), self.session_dir(&new_sid).join(&name)).await?;
                }
            }
            let attachments = self.session_dir(sid).join("attachments");
            if let Ok(mut rd) = fs::read_dir(&attachments).await {
                let dest = self.session_dir(&new_sid).join("attachments");
                fs::create_dir_all(&dest).await?;
                while let Some(entry) = rd.next_entry().await? {
                    if entry.file_type().await?.is_file() {
                        fs::copy(entry.path(), dest.join(entry.file_name())).await?;
                    }
                }
            }
            self.write_meta(&meta).await?;
            Ok(meta)
        }.await;
        if result.is_err() { let _ = self.delete_session(&new_sid).await; }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mh_model::ChatMessage;
    use std::collections::BTreeMap;
    fn state(sid: &str, turns: u32, messages: Vec<ChatMessage>) -> ConversationState {
        ConversationState { session_id: sid.into(), turns, total_steps: turns,
            total_prompt_tokens: turns as u64 * 10, total_cache_hit_tokens: 0,
            total_completion_tokens: turns as u64, messages }
    }
    #[tokio::test]
    async fn rewind_and_branch_keep_state_and_events_consistent() {
        let root = std::env::temp_dir().join(format!("mh-edit-{}", uuid::Uuid::new_v4()));
        let store = TrajectoryStore::new(&root);
        let now = Utc::now();
        let mut meta = SessionMeta { session_id: "s".into(), task: "first".into(),
            model: "mock".into(), status: SessionStatus::Completed, summary: "done".into(),
            created_at: now, updated_at: now, turns: 0, total_steps: 0,
            total_prompt_tokens: 0, total_cache_hit_tokens: 0, total_completion_tokens: 0,
            profile: Default::default(), parent_session_id: None, forked_from_step: None,
            role_call_counts: BTreeMap::new(), model_call_counts: BTreeMap::new() };
        store.init_session(&meta).await.unwrap();
        let mut messages = vec![ChatMessage::system("immutable")];
        for turn in 1..=2 {
            store.append_event(&TrajectoryStore::make_event("s", HarnessEvent::TurnStarted {
                turn_index: turn, task: format!("task{}", turn),
            })).await.unwrap();
            store.record_turn_start(&format!("task{}", turn), state("s", turn - 1, messages.clone())).await.unwrap();
            messages.push(ChatMessage::user(format!("task{}", turn)));
            messages.push(ChatMessage::user(format!("result{}", turn)));
            let after = state("s", turn, messages.clone());
            store.save_conversation_state(&after).await.unwrap();
            meta.turns = turn;
            meta.total_steps = turn;
            store.write_meta(&meta).await.unwrap();
            store.append_step_checkpoint("s", &StepCheckpoint { step: turn, turn,
                saved_at: now, messages: messages.clone() }).await.unwrap();
            store.record_turn_end(&after).await.unwrap();
        }
        let fork = store.fork_turn("s", 1).await.unwrap();
        assert_eq!(fork.turns, 1);
        assert_eq!(store.load_conversation_state(&fork.session_id).await.unwrap().messages.len(), 3);
        assert_eq!(store.load_conversation_state("s").await.unwrap().messages.len(), 5);
        // Missing per-round snapshots on old versions are reconstructed from exact checkpoints.
        fs::remove_dir_all(store.session_dir(&fork.session_id).join("turns")).await.unwrap();
        store.rewind_turn(&fork.session_id, 1).await.unwrap();
        assert_eq!(store.read_meta(&fork.session_id).await.unwrap().turns, 0);
        assert_eq!(store.rewind_turn("s", 2).await.unwrap(), "task2");
        assert_eq!(store.read_meta("s").await.unwrap().turns, 1);
        assert_eq!(store.load_events("s").await.unwrap().len(), 1);
        assert_eq!(store.list_checkpoint_steps("s").await.unwrap(), vec![1]);
        store.rewind_turn("s", 1).await.unwrap();
        assert_eq!(store.load_conversation_state("s").await.unwrap().messages[0].role, "system");
        assert_eq!(store.load_events("s").await.unwrap().len(), 0);
        assert_eq!(store.read_meta("s").await.unwrap().task, "");
        assert!(store.fork_turn("s", 1).await.is_err());
        fs::remove_dir_all(root).await.unwrap();
    }
}
}
