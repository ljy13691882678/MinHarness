//! Explicit bulk-storage wipe list, not a general Root/shell risk classifier.
//! Unknown executables, interpreters and ordinary writes are intentionally not gated.
use std::collections::HashMap;

pub(crate) fn storage_wipe_reason(command: &str) -> Option<String> {
    inspect(command, &mut HashMap::new(), 0)
}

fn basename(word: &str) -> &str {
    word.rsplit('/').next().unwrap_or(word)
}

/// Small lexical scanner: preserve quoted shell bodies as one argument, remove quote
/// splicing, and split only unquoted command separators. It never executes input.
fn commands(input: &str) -> Vec<Vec<String>> {
    let mut out = Vec::new();
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quote = None;
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some('\''), '\'') | (Some('"'), '"') => quote = None,
            (Some('\''), _) => word.push(c),
            (_, '\\') => {
                if let Some(next) = chars.next() {
                    if next != '\n' { word.push(next); }
                }
            }
            (Some('"'), _) => word.push(c),
            (None, '\'') | (None, '"') => quote = Some(c),
            (None, ';' | '\n' | '|' | '&' | '(' | ')') => {
                if !word.is_empty() { words.push(std::mem::take(&mut word)); }
                if !words.is_empty() { out.push(std::mem::take(&mut words)); }
            }
            (None, c) if c.is_whitespace() => {
                if !word.is_empty() { words.push(std::mem::take(&mut word)); }
            }
            _ => word.push(c),
        }
    }
    if !word.is_empty() { words.push(word); }
    if !words.is_empty() { out.push(words); }
    out
}

fn expand(word: &str, vars: &HashMap<String, String>) -> String {
    let mut result = word.to_string();
    // Resolve only known literal assignments. Dynamic substitutions are not guessed.
    for (name, value) in vars {
        result = result.replace(&format!("${{{}}}", name), value);
        if result == format!("${}", name) { result = value.clone(); }
        result = result.replace(&format!("${}/", name), &format!("{}/", value));
    }
    result
}

fn normalize_path(path: &str) -> String {
    let mut parts = Vec::new();
    for part in path.trim().split('/') {
        match part {
            "" | "." => {}
            ".." => { parts.pop(); }
            _ => parts.push(part),
        }
    }
    format!("/{}", parts.join("/"))
}

/// These are whole datasets, not every file located below a privileged path.
fn whole_storage_target(raw: &str) -> bool {
    let raw = raw.trim().trim_start_matches("of=");
    if !raw.starts_with('/') { return false; }
    let path = normalize_path(raw);
    let path = path.trim_end_matches('/');
    let root = path.strip_suffix("/{*,.*}")
        .or_else(|| path.strip_suffix("/*"))
        .or_else(|| path.strip_suffix("/.*"))
        .unwrap_or(path);
    matches!(root,
        "" | "/" | "/data" | "/data/media" | "/data/media/0" |
        "/sdcard" | "/mnt/sdcard" | "/storage/emulated" | "/storage/emulated/0" |
        "/storage/self/primary" | "/mnt/user/0/primary" |
        "/mnt/runtime/default/emulated/0" | "/mnt/runtime/read/emulated/0" |
        "/mnt/runtime/write/emulated/0" | "/mnt/runtime/full/emulated/0" |
        "/data/user" | "/data/user/0" | "/data/data"
    )
}

fn data_partition(raw: &str) -> bool {
    let raw = raw.trim_start_matches("of=");
    let path = normalize_path(raw);
    if !path.starts_with("/dev/block/") { return false; }
    matches!(basename(&path).to_ascii_lowercase().as_str(),
        "userdata" | "data" | "metadata" | "internal" | "sdcard" | "media")
}

fn is_dataset_label(word: &str) -> bool {
    matches!(word.to_ascii_lowercase().as_str(),
        "data" | "userdata" | "internal" | "internal_storage" | "internal-storage" |
        "sdcard" | "media" | "metadata" | "all")
}

fn inspect(command: &str, vars: &mut HashMap<String, String>, depth: u8) -> Option<String> {
    if depth > 8 { return None; }
    for raw in commands(command) {
        let mut words: Vec<String> = raw.iter().map(|s| expand(s, vars)).collect();
        let mut start = 0;
        while let Some(word) = words.get(start) {
            if let Some((name, value)) = word.split_once('=') {
                if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    vars.insert(name.to_string(), value.to_string());
                    start += 1;
                    continue;
                }
            }
            let base = basename(word);
            if matches!(base, "env" | "command" | "nohup" | "time" | "busybox" | "toybox"
                | "do" | "then" | "else" | "!") {
                start += 1;
                continue;
            }
            break;
        }
        if start >= words.len() { continue; }
        for word in &mut words[start..] { *word = expand(word, vars); }
        let bin = basename(&words[start]).to_ascii_lowercase();
        let args = &words[start + 1..];
        // Privilege wrappers / shell -c do not themselves require approval.
        if matches!(bin.as_str(), "su" | "sudo" | "doas" | "sh" | "bash" | "ash" | "zsh") {
            if let Some(index) = args.iter().position(|a| a == "-c" || a == "--command") {
                if let Some(body) = args.get(index + 1) {
                    if let Some(reason) = inspect(body, vars, depth + 1) { return Some(reason); }
                }
            } else if matches!(bin.as_str(), "sudo" | "doas") {
                if let Some(index) = args.iter().position(|a| !a.starts_with('-')) {
                    if let Some(reason) = inspect(&args[index..].join(" "), vars, depth + 1) { return Some(reason); }
                }
            }
            continue;
        }
        if matches!(bin.as_str(), "eval" | "exec") {
            if let Some(reason) = inspect(&args.join(" "), vars, depth + 1) { return Some(reason); }
            continue;
        }
        let targets_whole = args.iter().any(|a| whole_storage_target(a));
        let targets_partition = args.iter().any(|a| data_partition(a));
        let format = bin.starts_with("mkfs") || matches!(bin.as_str(),
            "mke2fs" | "make_ext4fs" | "make_f2fs" | "newfs_msdos" | "blkdiscard" | "wipefs" | "format");
        if format && (targets_whole || targets_partition || args.iter().any(|a| is_dataset_label(a))) {
            return Some("格式化/擦除 data 或内部存储分区".into());
        }
        if matches!(bin.as_str(), "dd" | "shred" | "truncate") && targets_partition {
            return Some("覆盖/清空用户数据分区".into());
        }
        if bin == "rm" && targets_whole {
            return Some("清空整个 data 或内部存储目录".into());
        }
        if bin == "find" && targets_whole && args.iter().any(|a| a == "-delete" || a == "rm") {
            return Some("批量删除整个 data 或内部存储".into());
        }
        if bin == "fastboot" && (args.iter().any(|a| a == "-w") ||
            (args.iter().any(|a| a == "erase" || a.starts_with("format")) && args.iter().any(|a| is_dataset_label(a)))) {
            return Some("fastboot 清除用户数据/内部存储".into());
        }
        if matches!(bin.as_str(), "twrp" | "recovery" | "wipe") &&
            (args.iter().any(|a| a == "--wipe_data" || a == "--wipe-data" || a == "--format_data") ||
            (args.iter().any(|a| a == "wipe" || a == "format" || bin == "wipe") &&
                args.iter().any(|a| is_dataset_label(a) || whole_storage_target(a)))) {
            return Some("Recovery 清除 data/内部存储".into());
        }
        if bin == "sm" && args.first().is_some_and(|a| a == "format") {
            return Some("存储卷格式化".into());
        }
        if matches!(bin.as_str(), "am" | "cmd") && args.iter().any(|a|
            a == "android.intent.action.FACTORY_RESET" || a == "android.intent.action.MASTER_CLEAR" ||
            a == "wipe-data" || a == "--wipe_data") {
            return Some("恢复出厂/清除全部用户数据".into());
        }
        if targets_partition && words.iter().any(|a| a == ">" || a == ">>" || a == "tee") {
            return Some("直接覆盖用户数据分区".into());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_listed_whole_data_or_storage_operations_match() {
        for command in [
            "mkfs.ext4 /data", "mkfs.f2fs /dev/block/by-name/userdata",
            "mke2fs /dev/block/bootdevice/by-name/userdata", "twrp wipe data", "twrp wipe internal",
            "recovery --wipe_data", "fastboot -w", "fastboot format:ext4 userdata",
            "rm -rf /data", "r'm' -rf /sdcard/*", "busybox r\\m -rf /storage/emulated/0/",
            "find /data/media/0 -mindepth 1 -delete", "rm -rf /data/../data/*",
            "su -M -c 'rm -rf /sdcard'", "sh -c \"twrp wipe data\"",
            "TARGET=/data; rm -rf ${TARGET}/*", "dd if=/dev/zero of=/dev/block/by-name/userdata",
            "sm format private", "am broadcast -a android.intent.action.FACTORY_RESET",
            "echo 0 > /dev/block/by-name/userdata",
        ] { assert!(storage_wipe_reason(command).is_some(), "{}", command); }
    }
    #[test]
    fn ordinary_root_operations_and_literal_examples_do_not_match() {
        for command in [
            "su -c id", "su -M -c 'echo 1 > /sys/class/test/value'", "sh -c 'id; reboot'",
            "python3 /data/local/tmp/fix.py", "chmod -R 755 /data/adb/modules/demo",
            "chown -R root:root /data/user/0/com.example", "mount -o remount,rw /system",
            "setenforce 0", "resetprop test.value 1", "pm clear com.example", "pm uninstall com.example",
            "rm -rf /data/local/tmp/demo", "rm -rf /data/adb/modules/demo", "rm /sdcard/test.txt",
            "rm -rf /storage/emulated/0/Download/demo", "find /sdcard/Download/demo -delete",
            "dd if=/dev/block/by-name/userdata of=/sdcard/backup.img", "mkfs.ext4 /data/local/tmp/test.img",
            "cat /dev/block/by-name/userdata", "ls /sdcard", "echo 'rm -rf /data'",
            "printf '%s' 'mkfs.ext4 /data'", "reboot", "ksud module install /sdcard/module.zip",
        ] { assert!(storage_wipe_reason(command).is_none(), "{}", command); }
    }
}
