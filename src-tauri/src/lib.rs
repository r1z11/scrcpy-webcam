use serde::Serialize;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::Mutex;
use tauri::State;

#[derive(Serialize)]
pub struct VideoDevice {
    pub path: String,
    pub name: String,
    pub is_loopback: bool,
}

// Store the active scrcpy process child ID to allow stopping it
#[derive(Default)]
struct AppState {
    child_pid: Mutex<Option<u32>>,
}

#[tauri::command]
fn get_adb_devices() -> Result<Vec<String>, String> {
    let output = Command::new("adb")
        .arg("devices")
        .output()
        .map_err(|e| format!("Failed to run adb: {}", e))?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let devices = stdout
        .lines()
        .skip(1) // Skip "List of devices attached"
        .filter_map(|line| {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 && parts[1] == "device" {
                Some(parts[0].to_string())
            } else {
                None
            }
        })
        .collect();

    Ok(devices)
}

#[tauri::command]
fn get_v4l2_devices() -> Result<Vec<VideoDevice>, String> {
    let mut devices = Vec::new();
    let v4l_path = Path::new("/sys/class/video4linux");

    if !v4l_path.exists() {
        return Ok(devices);
    }

    if let Ok(entries) = fs::read_dir(v4l_path) {
        for entry in entries.flatten() {
            let dev_name = entry.file_name().to_string_lossy().to_string(); // e.g. "video0"
            let sys_dir = entry.path();

            let card_name_path = sys_dir.join("name");
            let name = if card_name_path.exists() {
                fs::read_to_string(card_name_path)
                    .unwrap_or_else(|_| dev_name.clone())
                    .trim()
                    .to_string()
            } else {
                dev_name.clone()
            };

            // Check if driver or name contains loopback indicators
            let is_loopback = name.to_lowercase().contains("loopback")
                || name.to_lowercase().contains("android webcam")
                || name.to_lowercase().contains("dummy");

            devices.push(VideoDevice {
                path: format!("/dev/{}", dev_name),
                name,
                is_loopback,
            });
        }
    }

    // Sort devices numerically (/dev/video0, /dev/video1, etc.)
    devices.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(devices)
}

#[tauri::command]
fn start_scrcpy(
    state: State<AppState>,
    device_id: String,
    resolution: String,
    fps: String,
    v4l2_sink: String,
) -> Result<String, String> {
    // 1. Ensure permissions are set on the v4l2 device (Linux only)
    #[cfg(target_os = "linux")]
    if !v4l2_sink.is_empty() {
        let _ = std::process::Command::new("sudo")
            .args(["chmod", "666", &v4l2_sink])
            .output();
    }

    // 2. Build and launch scrcpy
    let mut args = vec![
        "-s".to_string(),
        device_id,
        "--video-source=camera".to_string(),
        "--no-audio".to_string(),
    ];

    if !resolution.is_empty() {
        args.push(format!("--camera-size={}", resolution));
    }
    if !fps.is_empty() {
        args.push(format!("--max-fps={}", fps));
    }
    if !v4l2_sink.is_empty() {
        args.push(format!("--v4l2-sink={}", v4l2_sink));
    }

    let child = std::process::Command::new("scrcpy")
        .args(&args)
        .spawn()
        .map_err(|e| format!("Failed to start scrcpy: {}", e))?;

    let pid = child.id();
    *state.child_pid.lock().unwrap() = Some(pid);

    Ok(format!("Started scrcpy (PID: {})", pid))
}

#[tauri::command]
fn ensure_v4l2loopback() -> Result<String, String> {
    // Tries to load v4l2loopback with a custom label if not already loaded
    let output = std::process::Command::new("pkexec")
        .args([
            "modprobe",
            "v4l2loopback",
            "exclusive_caps=1",
            "card_label=Android Webcam",
        ])
        .output()
        .map_err(|e| format!("Failed to execute modprobe: {}", e))?;

    if output.status.success() {
        Ok("v4l2loopback loaded successfully".to_string())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).to_string())
    }
}

#[tauri::command]
fn stop_scrcpy(state: State<AppState>) -> Result<String, String> {
    let mut pid_guard = state.child_pid.lock().unwrap();
    if let Some(pid) = *pid_guard {
        #[cfg(target_os = "windows")]
        let _ = Command::new("taskkill")
            .args(["/F", "/PID", &pid.to_string()])
            .output();

        #[cfg(not(target_os = "windows"))]
        let _ = Command::new("kill").arg(pid.to_string()).output();

        *pid_guard = None;
        Ok("scrcpy stopped".to_string())
    } else {
        Err("No active scrcpy process running".to_string())
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_shell::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            get_adb_devices,
            start_scrcpy,
            stop_scrcpy,
            get_v4l2_devices
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_adb_parsing() {
        let mock_adb_output = "List of devices attached\nRZ8N229JERT\tdevice\n123456789\toffline\n";

        let devices: Vec<&str> = mock_adb_output
            .lines()
            .skip(1)
            .filter_map(|line| {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 2 && parts[1] == "device" {
                    Some(parts[0])
                } else {
                    None
                }
            })
            .collect();

        assert_eq!(devices, vec!["RZ8N229JERT"]);
    }
}
