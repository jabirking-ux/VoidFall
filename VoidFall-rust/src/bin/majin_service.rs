#![windows_subsystem = "windows"]

use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn programdata_dir() -> PathBuf {
    let base = std::env::var("PROGRAMDATA").unwrap_or_else(|_| "C:\\ProgramData".to_string());
    PathBuf::from(base).join("MajinSonic")
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let target_exe = args
        .windows(2)
        .find(|w| w[0] == "--exe")
        .map(|w| PathBuf::from(&w[1]))
        .unwrap_or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.join("voidfall.exe")))
                .unwrap_or_else(|| PathBuf::from("voidfall.exe"))
        });

    let exe_name = target_exe
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "voidfall.exe".to_string());

    let dir = programdata_dir();
    let _ = std::fs::create_dir_all(&dir);
    let clean_file = dir.join("clean_exit");
    let active_file = dir.join("majin_active");
    let heartbeat_file = dir.join("majin_heartbeat");
    let kc_file = dir.join("killcount.txt");

    loop {
        if clean_file.is_file() || !active_file.is_file() {
            let _ = std::fs::remove_file(&clean_file);
            break;
        }

        use std::os::windows::process::CommandExt;
        let is_running = Command::new("tasklist")
            .args(["/NH"])
            .creation_flags(0x0800_0000)
            .output()
            .map(|o| {
                let out = String::from_utf8_lossy(&o.stdout).to_lowercase();
                out.contains(&exe_name.to_lowercase())
                    || out.contains("voidfall.exe")
                    || out.contains("voidfall-noc.exe")
            })
            .unwrap_or(true);

        if !is_running {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let mut count = 1u32;
            if let Ok(txt) = std::fs::read_to_string(&kc_file) {
                let parts: Vec<&str> = txt.trim().split_whitespace().collect();
                if parts.len() == 2 {
                    if let (Ok(ts), Ok(prev)) = (parts[0].parse::<u64>(), parts[1].parse::<u32>()) {
                        if now.saturating_sub(ts) <= 60 {
                            count = prev + 1;
                        }
                    }
                }
            }
            let _ = std::fs::write(&kc_file, format!("{} {}", now, count));
            let backoff = if count > 15 {
                120
            } else if count > 10 {
                30
            } else if count > 5 {
                5
            } else {
                0
            };
            if backoff > 0 {
                std::thread::sleep(Duration::from_secs(backoff));
            }
            if clean_file.is_file() || !active_file.is_file() {
                let _ = std::fs::remove_file(&clean_file);
                break;
            }
            let now_hb = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let recent_majin = std::fs::read_to_string(&heartbeat_file)
                .ok()
                .and_then(|s| s.trim().parse::<u64>().ok())
                .is_some_and(|hb| now_hb.saturating_sub(hb) <= 2);
            if !recent_majin {
                break;
            }
            let _ = Command::new(&target_exe).arg("--majin-resume").spawn();
        }

        std::thread::sleep(Duration::from_millis(50));
    }
}
