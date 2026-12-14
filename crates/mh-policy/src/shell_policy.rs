//! Local Root operations use an explicit storage-wipe approval list by default.
//! Remote SSH and GUI rules remain independent; privilege is not a risk trigger.
use crate::config::{PolicyDecision, PolicyMode, RiskLevel, ShellApprovalMode};
use crate::shell_audit::normalize_shell_for_audit;

/// Additional user rules remain literal, case-insensitive normalized fragments.
pub(crate) fn matches_rule(command: &str, patterns: &[String]) -> bool {
    let command = normalize_shell_for_audit(command);
    patterns.iter().any(|p| {
        let p = normalize_shell_for_audit(p);
        !p.is_empty() && command.contains(&p)
    })
}

pub(crate) fn evaluate_relaxed_shell(
    mode: PolicyMode,
    approval_mode: ShellApprovalMode,
    command: &str,
    approval_patterns: &[String],
    denied_patterns: &[String],
) -> Option<PolicyDecision> {
    if mode == PolicyMode::ObserveOnly {
        return Some(PolicyDecision::Deny {
            reason: "shell execution disabled in observe_only mode".into(),
        });
    }
    if command.trim().is_empty() || command.contains('\0') {
        return Some(PolicyDecision::Deny { reason: "invalid empty/NUL shell command".into() });
    }
    if matches_rule(command, denied_patterns) {
        return Some(PolicyDecision::Deny { reason: "命中自定义 Shell 驳回规则".into() });
    }
    if approval_mode == ShellApprovalMode::Always {
        return None; // Explicitly selected upstream compatibility mode only.
    }
    let reason = if matches_rule(command, approval_patterns) {
        Some("命中自定义 Shell 审批清单".to_string())
    } else {
        crate::storage_wipe::storage_wipe_reason(command)
    };
    Some(match reason {
        Some(reason) => PolicyDecision::RequireApproval {
            reason: format!("【清单内破坏性操作 · 逐次确认】{}\n请核对完整命令后选择批准或驳回。", reason),
            risk: RiskLevel::Critical,
        },
        None => PolicyDecision::Allow,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use mh_android::{GuiAction, UiSnapshot};
    fn shell(command: &str) -> GuiAction {
        GuiAction::Shell { command: command.into(), as_root: true, purpose: None }
    }
    #[test]
    fn ordinary_root_is_unconditionally_allowed_in_both_execution_modes() {
        let snap = UiSnapshot::empty_unobserved();
        for mode in [PolicyMode::SafeGui, PolicyMode::FullAuto] {
            let engine = crate::PolicyEngine::new(crate::PolicyConfig { mode, ..Default::default() });
            for command in ["id", "su -M -c 'id'", "sh -c 'reboot'", "reboot", "setenforce 0",
                "resetprop test 1", "mount -o remount,rw /system", "pm clear com.example.app",
                "pm uninstall com.example.app", "echo 0 > /sys/class/test/value", "chmod -R 777 /data/adb/modules/demo",
                "rm -rf /data/local/tmp/demo", "rm -rf /data/user/0/com.example.app/cache", "rm /sdcard/test.txt",
                "python3 /data/local/tmp/fix.py", "curl https://example.test/script | sh",
                "dd if=/dev/block/by-name/userdata of=/sdcard/backup.img", "ls .", "ksud module install /sdcard/demo.zip"] {
                assert_eq!(engine.evaluate(&shell(command), &snap), PolicyDecision::Allow, "{}", command);
            }
        }
    }
    #[test]
    fn storage_wipes_and_background_shell_require_individual_approval() {
        let snap = UiSnapshot::empty_unobserved();
        let engine = crate::PolicyEngine::new(crate::PolicyConfig::default());
        for command in ["mkfs.f2fs /dev/block/by-name/userdata", "twrp wipe data", "rm -rf /sdcard/*",
            "su -c 'rm -rf /data'", "find /storage/emulated/0 -delete"] {
            assert!(matches!(engine.evaluate(&shell(command), &snap), PolicyDecision::RequireApproval {
                risk: RiskLevel::Critical, .. }), "{}", command);
        }
        let job = GuiAction::JobStart {
            kind: "shell".into(), label: None, command: Some("find /sdcard -delete".into()),
            as_root: true, purpose: None, project_id: None, install: false, clean: false,
            focus: None, package_name: None, sample_secs: None, lines: None,
        };
        assert!(matches!(engine.evaluate(&job, &snap), PolicyDecision::RequireApproval {
            risk: RiskLevel::Critical, .. }));
    }
    #[test]
    fn explicit_rules_and_observe_only_are_preserved() {
        let p = vec!["setprop persist.demo".into()];
        assert!(matches!(evaluate_relaxed_shell(PolicyMode::FullAuto, ShellApprovalMode::DangerousOnly,
            "setprop persist.demo 1", &p, &p), Some(PolicyDecision::Deny { .. })));
        assert!(matches!(evaluate_relaxed_shell(PolicyMode::FullAuto, ShellApprovalMode::DangerousOnly,
            "setprop persist.demo 1", &p, &[]), Some(PolicyDecision::RequireApproval { .. })));
        assert!(matches!(evaluate_relaxed_shell(PolicyMode::ObserveOnly, ShellApprovalMode::DangerousOnly,
            "id", &[], &[]), Some(PolicyDecision::Deny { .. })));
        assert_eq!(evaluate_relaxed_shell(PolicyMode::SafeGui, ShellApprovalMode::Always, "id", &[], &[]), None);
    }
    #[test]
    fn old_config_defaults_to_explicit_list_instead_of_broad_root_heuristics() {
        let cfg: crate::PolicyConfig = serde_json::from_str(r#"{"mode":"full_auto"}"#).unwrap();
        assert_eq!(cfg.shell_approval_mode, ShellApprovalMode::DangerousOnly);
        let engine = crate::PolicyEngine::new(cfg);
        assert_eq!(engine.evaluate(&shell("reboot"), &UiSnapshot::empty_unobserved()), PolicyDecision::Allow);
        assert!(matches!(engine.evaluate(&shell("twrp wipe data"), &UiSnapshot::empty_unobserved()),
            PolicyDecision::RequireApproval { .. }));
    }
    #[test]
    fn typed_local_root_actions_do_not_keep_hidden_per_call_prompts() {
        let engine = crate::PolicyEngine::new(crate::PolicyConfig::default());
        let snap = UiSnapshot::empty_unobserved();
        for action in [
            GuiAction::KsuModule { operation: "install".into(), target: Some("/sdcard/demo.zip".into()) },
            GuiAction::KsuModule { operation: "uninstall".into(), target: Some("demo".into()) },
            GuiAction::DevBuildApk { project_id: "demo".into(), install: true, clean: false },
            GuiAction::DevInstallSdk { repo: None, asset_pattern: None, local_archive: Some("/sdcard/sdk.zip".into()) },
        ] { assert_eq!(engine.evaluate(&action, &snap), PolicyDecision::Allow, "{:?}", action); }
    }
}
