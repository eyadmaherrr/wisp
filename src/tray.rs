//! Notification-area icon, its generated artwork, and "Start with Windows".

use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const WM_TRAY: u32 = WM_APP + 1;
const TRAY_ID: u32 = 1;
const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_VALUE: PCWSTR = w!("Wisp");

/// Draw the app icon in code (no .ico resource needed): a blue→violet orb with a soft highlight.
pub fn make_icon() -> HICON {
    unsafe {
        let size = GetSystemMetrics(SM_CXSMICON).max(16);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size, biHeight: -size, biPlanes: 1, biBitCount: 32,
                biCompression: BI_RGB.0, ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let Ok(color) = CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) else {
            return LoadIconW(None, IDI_APPLICATION).unwrap_or_default();
        };
        let px = std::slice::from_raw_parts_mut(bits as *mut u32, (size * size) as usize);
        let s = size as f32;
        let (c, r) = (s / 2.0, s * 0.46);
        let (hx, hy, hr) = (s * 0.36, s * 0.34, s * 0.16);
        for y in 0..size {
            for x in 0..size {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let d = ((fx - c).powi(2) + (fy - c).powi(2)).sqrt();
                let cov = (r - d + 0.5).clamp(0.0, 1.0);
                // Vertical gradient #66BFFF → #A68CFF.
                let t = fy / s;
                let mut rgb = [0.40 + 0.25 * t, 0.75 - 0.20 * t, 1.0];
                // Highlight.
                let hd = ((fx - hx).powi(2) + (fy - hy).powi(2)).sqrt();
                let h = (1.0 - hd / hr).clamp(0.0, 1.0) * 0.85;
                for ch in &mut rgb { *ch = *ch + (1.0 - *ch) * h; }
                let a = (cov * 255.0) as u32;
                let to = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u32;
                px[(y * size + x) as usize] = (a << 24) | (to(rgb[0]) << 16) | (to(rgb[1]) << 8) | to(rgb[2]);
            }
        }
        let mask = CreateBitmap(size, size, 1, 1, None);
        let ii = ICONINFO { fIcon: TRUE, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color };
        let icon = CreateIconIndirect(&ii).unwrap_or_default();
        let _ = DeleteObject(mask.into());
        let _ = DeleteObject(color.into());
        icon
    }
}

fn data(hwnd: HWND, icon: HICON, tip: &str) -> NOTIFYICONDATAW {
    let mut nid = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ID,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: WM_TRAY,
        hIcon: icon,
        ..Default::default()
    };
    for (dst, src) in nid.szTip.iter_mut().zip(tip.encode_utf16().take(127)) { *dst = src; }
    nid
}

pub fn add(hwnd: HWND, icon: HICON, tip: &str) {
    unsafe { let _ = Shell_NotifyIconW(NIM_ADD, &data(hwnd, icon, tip)); }
}

pub fn set_tip(hwnd: HWND, icon: HICON, tip: &str) {
    unsafe { let _ = Shell_NotifyIconW(NIM_MODIFY, &data(hwnd, icon, tip)); }
}

pub fn remove(hwnd: HWND) {
    let nid = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: TRAY_ID, ..Default::default() };
    unsafe { let _ = Shell_NotifyIconW(NIM_DELETE, &nid); }
}

// ------------------------------------------------------------- autostart

pub fn autostart_enabled() -> bool {
    unsafe {
        RegGetValueW(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE, RRF_RT_REG_SZ, None, None, None) == ERROR_SUCCESS
    }
}

/// Adds or removes Wisp from HKCU\...\Run (per-user, no admin rights needed).
pub fn set_autostart(on: bool) -> Result<()> {
    unsafe {
        if on {
            let exe = std::env::current_exe().map_err(|_| windows::core::Error::from_thread())?;
            let val = format!("\"{}\"", exe.display());
            let wide: Vec<u16> = val.encode_utf16().chain(std::iter::once(0)).collect();
            RegSetKeyValueW(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE, REG_SZ.0,
                Some(wide.as_ptr() as *const _), (wide.len() * 2) as u32).ok()
        } else {
            let r = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE);
            if r == ERROR_SUCCESS || r == ERROR_FILE_NOT_FOUND { Ok(()) } else { r.ok() }
        }
    }
}
