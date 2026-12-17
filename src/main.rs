#![windows_subsystem = "windows"]

use discord_rich_presence::{activity, DiscordIpc, DiscordIpcClient};
use std::{thread, time, ffi::OsStr, os::windows::ffi::OsStrExt};
use tray_item::{TrayItem, IconSource};
use windows::{
    core::PCWSTR,
    Win32::Foundation::{HWND, ERROR_ALREADY_EXISTS},
    Win32::System::Threading::CreateMutexW,
    Win32::UI::WindowsAndMessaging::{
        FindWindowW, GetWindowTextW, MessageBoxW, MB_ICONINFORMATION, MB_OK,
    },
};

fn to_pcwstr(text: &str) -> Vec<u16> {
    OsStr::new(text).encode_wide().chain(Some(0)).collect()
}

fn get_sumatra_title() -> Option<String> {
    unsafe {
        let class_name = to_pcwstr("SUMATRA_PDF_FRAME");
        let hwnd: HWND = FindWindowW(PCWSTR(class_name.as_ptr()), PCWSTR::null());

        if hwnd.0 == 0 { return None; }

        let mut buffer = [0u16; 512];
        let len = GetWindowTextW(hwnd, &mut buffer);

        if len > 0 {
            return Some(String::from_utf16_lossy(&buffer[..len as usize]));
        }
        None
    }
}

fn truncate_characters(text: &str, max_characters: usize) -> String {
    text.chars().take(max_characters).collect()
}

fn get_document_info(full_title: &str) -> (String, Option<String>) {
    let title = full_title
        .strip_suffix(" - SumatraPDF")
        .unwrap_or(full_title)
        .trim();

    let filename = [" - [", " – [", " — ["]
        .iter()
        .copied()
        .filter_map(|separator| title.rsplit_once(separator))
        .filter(|(_, suffix)| suffix.ends_with(']'))
        .max_by_key(|(filename, _)| filename.len())
        .map_or(title, |(filename, _)| filename.trim_end());

    let (name, extension) = match filename.rsplit_once('.') {
        Some((name, extension)) if !name.is_empty() && !extension.is_empty() => {
            (name, Some(extension.to_ascii_uppercase()))
        }
        _ => (filename, None),
    };

    (truncate_characters(name, 128), extension)
}

fn monitor_loop() {
    let client_id = "1332844037194911775";
    
    loop {
        let mut client = match DiscordIpcClient::new(client_id) {
            Ok(c) => c,
            Err(_) => {
                thread::sleep(time::Duration::from_secs(10));
                continue;
            }
        };

        if client.connect().is_ok() {
            loop {
                if let Some(full_title) = get_sumatra_title() {
                    let (document_title, extension) = get_document_info(&full_title);
                    let state = extension.map_or_else(
                        || "Reading Document".to_owned(),
                        |extension| format!("Document extension: {extension}"),
                    );
                    let state = truncate_characters(&state, 128);
                    
                    let payload = activity::Activity::new()
                        .state(&state)
                        .details(&document_title)
                        .assets(activity::Assets::new()
                            .large_image("sumatra-512")
                            .large_text("SumatraPDF"));

                    if client.set_activity(payload).is_err() {
                        break; 
                    }
                } else {
                    let _ = client.clear_activity();
                }
                thread::sleep(time::Duration::from_secs(5));
            }
        }
        
        thread::sleep(time::Duration::from_secs(10));
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mutex_name = to_pcwstr("Camel-RPC-SingleInstance");
    let _instance_mutex = match unsafe {
        CreateMutexW(None, true, PCWSTR(mutex_name.as_ptr()))
    } {
        Ok(mutex) => mutex,
        Err(error) => {
            let title = to_pcwstr("Camel");
            let message = to_pcwstr("Could not check whether Camel is already running.");
            unsafe {
                MessageBoxW(HWND(0), PCWSTR(message.as_ptr()), PCWSTR(title.as_ptr()), MB_OK | MB_ICONINFORMATION);
            }
            return Err(error.into());
        }
    };
    let already_running = std::io::Error::last_os_error().raw_os_error()
        == Some(ERROR_ALREADY_EXISTS.0 as i32);

    if already_running {
        let title = to_pcwstr("Camel");
        let message = to_pcwstr("Camel is already running!");
        unsafe {
            MessageBoxW(HWND(0), PCWSTR(message.as_ptr()), PCWSTR(title.as_ptr()), MB_OK | MB_ICONINFORMATION);
        }
        return Ok(());
    }

    let mut tray = TrayItem::new("Camel - SumatraRPC", IconSource::Resource("icon-name"))?;

    tray.add_label("Camel is running...")?;
    
    tray.add_menu_item("Exit", || {
        std::process::exit(0);
    })?;

    thread::spawn(move || {
        monitor_loop();
    });

    let mut message = std::mem::MaybeUninit::<windows::Win32::UI::WindowsAndMessaging::MSG>::uninit();
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{GetMessageW, TranslateMessage, DispatchMessageW};
        while GetMessageW(message.as_mut_ptr(), HWND(0), 0, 0).as_bool() {
            TranslateMessage(message.as_ptr());
            DispatchMessageW(message.as_ptr());
        }
    }

    Ok(())
}
