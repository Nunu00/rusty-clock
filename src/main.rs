#![windows_subsystem = "windows"]

mod config;
mod startup;

use config::Config;
use std::cell::RefCell;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, SYSTEMTIME, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject, GetDC, ReleaseDC,
    SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION,
    CLIP_DEFAULT_PRECIS, COLOR_WINDOW, DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS, FF_DONTCARE,
    HFONT, OUT_DEFAULT_PRECIS, CLEARTYPE_QUALITY,
};
use windows_sys::Win32::Graphics::GdiPlus::{
    FontStyleBold, GdipCreateFont, GdipCreateFontFamilyFromName, GdipCreateFromHDC,
    GdipCreateSolidFill, GdipCreateStringFormat, GdipDeleteBrush, GdipDeleteFont,
    GdipDeleteFontFamily, GdipDeleteGraphics, GdipDeleteStringFormat, GdipDrawString,
    GdipGraphicsClear, GdipSetStringFormatAlign, GdipSetStringFormatLineAlign,
    GdipSetTextRenderingHint, GdiplusShutdown, GdiplusStartup, GdiplusStartupInput, GpBrush,
    GpFont, GpFontFamily, GpGraphics, GpSolidFill, GpStringFormat, RectF, StringAlignmentCenter,
    TextRenderingHintAntiAlias, UnitPixel,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DispatchMessageW,
    GetCursorPos, GetDlgItem, GetMessageW, GetSystemMetrics, GetWindowLongW, GetWindowRect,
    KillTimer, LoadIconW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW, SendMessageW,
    SetForegroundWindow, SetTimer, SetWindowLongW, SetWindowPos, SetWindowTextW, ShowWindow,
    TrackPopupMenu, TranslateMessage, UpdateLayeredWindow, BM_GETCHECK, BM_SETCHECK,
    BS_AUTOCHECKBOX, BS_PUSHBUTTON, CBN_SELCHANGE, CBS_DROPDOWNLIST, CB_ADDSTRING, CB_GETCURSEL,
    CB_SETCURSEL, GWL_EXSTYLE, HTCAPTION, HWND_BOTTOM, IDI_APPLICATION, MF_SEPARATOR,
    MF_STRING, MSG, SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_HIDE,
    SW_SHOW, SW_SHOWNOACTIVATE, TPM_BOTTOMALIGN, TPM_LEFTALIGN, ULW_ALPHA, WINDOWPOS, WM_APP,
    WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_EXITSIZEMOVE, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
    WM_NCLBUTTONDOWN, WM_RBUTTONUP, WM_SETFONT, WM_TIMER, WM_WINDOWPOSCHANGING, WNDCLASSW,
    WS_CAPTION, WS_CHILD, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
    WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

const WM_TRAYICON: u32 = WM_APP + 1;
const TIMER_CLOCK: usize = 1;

// Tray menu IDs
const ID_TRAY_SETTINGS: usize = 1001;
const ID_TRAY_EXIT: usize = 1099;

// Settings dialog control IDs
const IDC_FONT_COMBO: i32 = 3001;
const IDC_SIZE_MINUS: i32 = 3002;
const IDC_SIZE_LABEL: i32 = 3003;
const IDC_SIZE_PLUS: i32 = 3004;
const IDC_MOVE_UP: i32 = 3005;
const IDC_Y_LABEL: i32 = 3006;
const IDC_MOVE_DOWN: i32 = 3007;
const IDC_STEP_COMBO: i32 = 3008;
const IDC_CHK_AUTOCENTER: i32 = 3009;
const IDC_CHK_SECONDS: i32 = 3010;
const IDC_CHK_LOCK: i32 = 3011;
const IDC_CHK_STARTUP: i32 = 3012;

const FONTS: &[&str] = &[
    "Segoe UI",
    "Segoe UI Variable Display",
    "Bahnschrift",
    "Calibri",
    "Cascadia Mono",
    "Consolas",
    "Arial",
    "Verdana",
    "Trebuchet MS",
    "Impact",
    "Georgia",
];

const STEPS: &[i32] = &[5, 10, 20, 50];

struct AppState {
    clock_hwnd: HWND,
    settings_hwnd: HWND,
    ui_font: HFONT,
    config: Config,
    last_text: String,
    wm_taskbar_created: u32,
}

thread_local! {
    static STATE: RefCell<Option<AppState>> = const { RefCell::new(None) };
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn format_time(show_seconds: bool) -> String {
    unsafe {
        let mut st: SYSTEMTIME = std::mem::zeroed();
        GetLocalTime(&mut st);
        if show_seconds {
            format!("{:02}:{:02}:{:02}", st.wHour, st.wMinute, st.wSecond)
        } else {
            format!("{:02}:{:02}", st.wHour, st.wMinute)
        }
    }
}

fn calc_window_size(cfg: &Config) -> (i32, i32) {
    let chars = if cfg.show_seconds { 5.6 } else { 3.8 };
    let w = (cfg.font_size * chars).ceil() as i32 + 48;
    let h = (cfg.font_size * 1.45).ceil() as i32 + 24;
    (w, h)
}

fn effective_x(cfg: &Config, width: i32) -> i32 {
    if cfg.auto_center_x || cfg.x < 0 {
        unsafe { (GetSystemMetrics(SM_CXSCREEN) - width) / 2 }
    } else {
        cfg.x
    }
}

fn render_clock(hwnd: HWND, cfg: &Config, text: &str) {
    let (width, height) = calc_window_size(cfg);
    let draw_x = effective_x(cfg, width);

    unsafe {
        let screen_dc = GetDC(std::ptr::null_mut());
        let mem_dc = CreateCompatibleDC(screen_dc);

        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = width;
        bmi.bmiHeader.biHeight = -height;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;

        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let hbmp = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        let old_bmp = SelectObject(mem_dc, hbmp as _);

        let mut graphics: *mut GpGraphics = std::ptr::null_mut();
        if GdipCreateFromHDC(mem_dc, &mut graphics) == 0 && !graphics.is_null() {
            GdipGraphicsClear(graphics, 0x00000000);
            GdipSetTextRenderingHint(graphics, TextRenderingHintAntiAlias);

            let mut family: *mut GpFontFamily = std::ptr::null_mut();
            let font_name = to_wide(&cfg.font_name);
            if GdipCreateFontFamilyFromName(font_name.as_ptr(), std::ptr::null_mut(), &mut family) != 0
                || family.is_null()
            {
                let fallback = to_wide("Segoe UI");
                GdipCreateFontFamilyFromName(fallback.as_ptr(), std::ptr::null_mut(), &mut family);
            }

            let mut font: *mut GpFont = std::ptr::null_mut();
            if !family.is_null() {
                GdipCreateFont(family, cfg.font_size, FontStyleBold, UnitPixel, &mut font);
            }

            let mut fmt: *mut GpStringFormat = std::ptr::null_mut();
            GdipCreateStringFormat(0, 0, &mut fmt);
            if !fmt.is_null() {
                GdipSetStringFormatAlign(fmt, StringAlignmentCenter);
                GdipSetStringFormatLineAlign(fmt, StringAlignmentCenter);
            }

            let wide_text = to_wide(text);
            let text_len = (wide_text.len() - 1) as i32;

            let mut brush: *mut GpSolidFill = std::ptr::null_mut();
            GdipCreateSolidFill(0xFFFFFFFF, &mut brush);
            if !font.is_null() && !brush.is_null() {
                let rect = RectF {
                    X: 0.0,
                    Y: 0.0,
                    Width: width as f32,
                    Height: height as f32,
                };
                GdipDrawString(
                    graphics,
                    wide_text.as_ptr(),
                    text_len,
                    font,
                    &rect,
                    fmt,
                    brush as *const GpBrush,
                );
            }

            if !brush.is_null() {
                GdipDeleteBrush(brush as *mut GpBrush);
            }
            if !fmt.is_null() {
                GdipDeleteStringFormat(fmt);
            }
            if !font.is_null() {
                GdipDeleteFont(font);
            }
            if !family.is_null() {
                GdipDeleteFontFamily(family);
            }
            GdipDeleteGraphics(graphics);
        }

        let pt_src = POINT { x: 0, y: 0 };
        let pt_dst = POINT { x: draw_x, y: cfg.y };
        let size = SIZE { cx: width, cy: height };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };

        UpdateLayeredWindow(
            hwnd,
            screen_dc,
            &pt_dst,
            &size,
            mem_dc,
            &pt_src,
            0,
            &blend,
            ULW_ALPHA,
        );

        SelectObject(mem_dc, old_bmp);
        DeleteObject(hbmp as _);
        DeleteDC(mem_dc);
        ReleaseDC(std::ptr::null_mut(), screen_dc);
    }
}

fn apply_lock_style(hwnd: HWND, locked: bool) {
    unsafe {
        let mut ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if locked {
            ex |= WS_EX_TRANSPARENT;
        } else {
            ex &= !WS_EX_TRANSPARENT;
        }
        SetWindowLongW(hwnd, GWL_EXSTYLE, ex as i32);
    }
}

fn add_tray_icon(hwnd: HWND) {
    unsafe {
        let hinstance = GetModuleHandleW(std::ptr::null());
        let icon = LoadIconW(hinstance, 1 as *const u16);
        let hicon = if !icon.is_null() {
            icon
        } else {
            LoadIconW(std::ptr::null_mut(), IDI_APPLICATION)
        };

        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        nid.uCallbackMessage = WM_TRAYICON;
        nid.hIcon = hicon;
        let tip = to_wide("RustyClock - Doppio click per Impostazioni");
        let len = tip.len().min(nid.szTip.len());
        nid.szTip[..len].copy_from_slice(&tip[..len]);
        Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

fn remove_tray_icon(hwnd: HWND) {
    unsafe {
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

fn show_tray_menu(hwnd: HWND) {
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let s_settings = to_wide("Impostazioni...");
        let s_exit = to_wide("Esci");
        AppendMenuW(menu, MF_STRING, ID_TRAY_SETTINGS, s_settings.as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        AppendMenuW(menu, MF_STRING, ID_TRAY_EXIT, s_exit.as_ptr());

        let mut pt: POINT = std::mem::zeroed();
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_BOTTOMALIGN,
            pt.x,
            pt.y,
            0,
            hwnd,
            std::ptr::null(),
        );
        DestroyMenu(menu);
    }
}

fn refresh_settings_ui(settings_hwnd: HWND, cfg: &Config) {
    if settings_hwnd.is_null() {
        return;
    }
    unsafe {
        let size_lbl = GetDlgItem(settings_hwnd, IDC_SIZE_LABEL);
        if !size_lbl.is_null() {
            let txt = to_wide(&format!("{} px", cfg.font_size as i32));
            SetWindowTextW(size_lbl, txt.as_ptr());
        }
        let y_lbl = GetDlgItem(settings_hwnd, IDC_Y_LABEL);
        if !y_lbl.is_null() {
            let txt = to_wide(&format!("Y: {} px", cfg.y));
            SetWindowTextW(y_lbl, txt.as_ptr());
        }
        let chk_ac = GetDlgItem(settings_hwnd, IDC_CHK_AUTOCENTER);
        if !chk_ac.is_null() {
            SendMessageW(chk_ac, BM_SETCHECK, if cfg.auto_center_x { 1 } else { 0 }, 0);
        }
        let chk_sec = GetDlgItem(settings_hwnd, IDC_CHK_SECONDS);
        if !chk_sec.is_null() {
            SendMessageW(chk_sec, BM_SETCHECK, if cfg.show_seconds { 1 } else { 0 }, 0);
        }
        let chk_lock = GetDlgItem(settings_hwnd, IDC_CHK_LOCK);
        if !chk_lock.is_null() {
            SendMessageW(chk_lock, BM_SETCHECK, if cfg.locked { 1 } else { 0 }, 0);
        }
        let chk_start = GetDlgItem(settings_hwnd, IDC_CHK_STARTUP);
        if !chk_start.is_null() {
            SendMessageW(chk_start, BM_SETCHECK, if startup::is_enabled() { 1 } else { 0 }, 0);
        }
    }
}

fn open_settings_window() {
    let existing = STATE.with(|cell| cell.borrow().as_ref().map(|s| s.settings_hwnd));
    if let Some(hwnd) = existing {
        if !hwnd.is_null() {
            STATE.with(|cell| {
                if let Some(s) = cell.borrow().as_ref() {
                    refresh_settings_ui(hwnd, &s.config);
                }
            });
            unsafe {
                ShowWindow(hwnd, SW_SHOW);
                SetForegroundWindow(hwnd);
            }
            return;
        }
    }

    let Some((cfg, ui_font)) = STATE.with(|cell| {
        cell.borrow()
            .as_ref()
            .map(|s| (s.config.clone(), s.ui_font))
    }) else {
        return;
    };

    unsafe {
        let hinstance = GetModuleHandleW(std::ptr::null());
        let cls = to_wide("RustyClock_SettingsClass");
        let title = to_wide("RustyClock - Impostazioni");

        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let win_w = 340;
        let win_h = 370;

        let hwnd = CreateWindowExW(
            0,
            cls.as_ptr(),
            title.as_ptr(),
            WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            (sw - win_w) / 2,
            (sh - win_h) / 2,
            win_w,
            win_h,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinstance,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            return;
        }

        let make_ctrl = |class: &str, text: &str, style: u32, x: i32, y: i32, w: i32, h: i32, id: i32| -> HWND {
            let c = to_wide(class);
            let t = to_wide(text);
            let h = CreateWindowExW(
                0,
                c.as_ptr(),
                t.as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                x,
                y,
                w,
                h,
                hwnd,
                id as _,
                hinstance,
                std::ptr::null(),
            );
            if !h.is_null() && !ui_font.is_null() {
                SendMessageW(h, WM_SETFONT, ui_font as WPARAM, 1);
            }
            h
        };

        // Font selector
        make_ctrl("STATIC", "Font:", 0, 16, 18, 80, 20, 0);
        let font_cb = make_ctrl(
            "COMBOBOX",
            "",
            (CBS_DROPDOWNLIST as u32) | WS_VSCROLL | WS_TABSTOP,
            100,
            14,
            210,
            220,
            IDC_FONT_COMBO,
        );
        let mut selected_font = 0usize;
        for (i, &f) in FONTS.iter().enumerate() {
            let w = to_wide(f);
            SendMessageW(font_cb, CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
            if f.eq_ignore_ascii_case(&cfg.font_name) {
                selected_font = i;
            }
        }
        SendMessageW(font_cb, CB_SETCURSEL, selected_font, 0);

        // Size controls
        make_ctrl("STATIC", "Dimensione:", 0, 16, 58, 80, 20, 0);
        make_ctrl("BUTTON", " - ", (BS_PUSHBUTTON as u32) | WS_TABSTOP, 100, 52, 48, 28, IDC_SIZE_MINUS);
        make_ctrl("STATIC", &format!("{} px", cfg.font_size as i32), 0x0001, 154, 58, 96, 20, IDC_SIZE_LABEL);
        make_ctrl("BUTTON", " + ", (BS_PUSHBUTTON as u32) | WS_TABSTOP, 260, 52, 50, 28, IDC_SIZE_PLUS);

        // Vertical position controls
        make_ctrl("STATIC", "Altezza (Y):", 0, 16, 98, 80, 20, 0);
        make_ctrl("BUTTON", "Su", (BS_PUSHBUTTON as u32) | WS_TABSTOP, 100, 92, 56, 28, IDC_MOVE_UP);
        make_ctrl("STATIC", &format!("Y: {} px", cfg.y), 0x0001, 160, 98, 88, 20, IDC_Y_LABEL);
        make_ctrl("BUTTON", "Giù", (BS_PUSHBUTTON as u32) | WS_TABSTOP, 254, 92, 56, 28, IDC_MOVE_DOWN);

        // Step selector
        make_ctrl("STATIC", "Step pixel:", 0, 16, 138, 80, 20, 0);
        let step_cb = make_ctrl(
            "COMBOBOX",
            "",
            (CBS_DROPDOWNLIST as u32) | WS_TABSTOP,
            100,
            134,
            210,
            150,
            IDC_STEP_COMBO,
        );
        let mut selected_step = 2usize;
        for (i, &st) in STEPS.iter().enumerate() {
            let w = to_wide(&format!("{} px", st));
            SendMessageW(step_cb, CB_ADDSTRING, 0, w.as_ptr() as LPARAM);
            if st == cfg.step_px {
                selected_step = i;
            }
        }
        SendMessageW(step_cb, CB_SETCURSEL, selected_step, 0);

        // Checkboxes
        make_ctrl("BUTTON", "Centra orizzontalmente (Auto)", (BS_AUTOCHECKBOX as u32) | WS_TABSTOP, 16, 180, 290, 24, IDC_CHK_AUTOCENTER);
        make_ctrl("BUTTON", "Mostra secondi", (BS_AUTOCHECKBOX as u32) | WS_TABSTOP, 16, 212, 290, 24, IDC_CHK_SECONDS);
        make_ctrl("BUTTON", "Blocca posizione (click-through)", (BS_AUTOCHECKBOX as u32) | WS_TABSTOP, 16, 244, 290, 24, IDC_CHK_LOCK);
        make_ctrl("BUTTON", "Avvia con Windows", (BS_AUTOCHECKBOX as u32) | WS_TABSTOP, 16, 276, 290, 24, IDC_CHK_STARTUP);

        STATE.with(|cell| {
            if let Some(s) = cell.borrow_mut().as_mut() {
                s.settings_hwnd = hwnd;
            }
        });
        refresh_settings_ui(hwnd, &cfg);
        SetForegroundWindow(hwnd);
    }
}

unsafe extern "system" fn settings_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CLOSE => {
            ShowWindow(hwnd, SW_HIDE);
            0
        }
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as i32;
            let code = ((wparam >> 16) & 0xFFFF) as u32;

            match id {
                IDC_FONT_COMBO if code == CBN_SELCHANGE => {
                    let cb = lparam as HWND;
                    let idx = SendMessageW(cb, CB_GETCURSEL, 0, 0) as usize;
                    if let Some(&font_name) = FONTS.get(idx) {
                        STATE.with(|cell| {
                            if let Some(s) = cell.borrow_mut().as_mut() {
                                s.config.font_name = font_name.to_string();
                                s.config.save();
                                let now = format_time(s.config.show_seconds);
                                s.last_text = now.clone();
                                render_clock(s.clock_hwnd, &s.config, &now);
                            }
                        });
                    }
                }
                IDC_STEP_COMBO if code == CBN_SELCHANGE => {
                    let cb = lparam as HWND;
                    let idx = SendMessageW(cb, CB_GETCURSEL, 0, 0) as usize;
                    if let Some(&st) = STEPS.get(idx) {
                        STATE.with(|cell| {
                            if let Some(s) = cell.borrow_mut().as_mut() {
                                s.config.step_px = st;
                                s.config.save();
                            }
                        });
                    }
                }
                IDC_SIZE_MINUS | IDC_SIZE_PLUS => {
                    STATE.with(|cell| {
                        if let Some(s) = cell.borrow_mut().as_mut() {
                            let delta = if id == IDC_SIZE_PLUS { 8.0 } else { -8.0 };
                            s.config.font_size = (s.config.font_size + delta).clamp(32.0, 320.0);
                            s.config.save();
                            let now = format_time(s.config.show_seconds);
                            s.last_text = now.clone();
                            render_clock(s.clock_hwnd, &s.config, &now);
                            refresh_settings_ui(hwnd, &s.config);
                        }
                    });
                }
                IDC_MOVE_UP | IDC_MOVE_DOWN => {
                    STATE.with(|cell| {
                        if let Some(s) = cell.borrow_mut().as_mut() {
                            let delta = if id == IDC_MOVE_UP {
                                -s.config.step_px
                            } else {
                                s.config.step_px
                            };
                            let sh = GetSystemMetrics(SM_CYSCREEN);
                            s.config.y = (s.config.y + delta).clamp(0, sh - 40);
                            s.config.save();
                            let now = format_time(s.config.show_seconds);
                            s.last_text = now.clone();
                            render_clock(s.clock_hwnd, &s.config, &now);
                            refresh_settings_ui(hwnd, &s.config);
                        }
                    });
                }
                IDC_CHK_AUTOCENTER => {
                    let checked = SendMessageW(lparam as HWND, BM_GETCHECK, 0, 0) != 0;
                    STATE.with(|cell| {
                        if let Some(s) = cell.borrow_mut().as_mut() {
                            s.config.auto_center_x = checked;
                            if !checked {
                                let (w, _) = calc_window_size(&s.config);
                                s.config.x = (GetSystemMetrics(SM_CXSCREEN) - w) / 2;
                            }
                            s.config.save();
                            let now = format_time(s.config.show_seconds);
                            s.last_text = now.clone();
                            render_clock(s.clock_hwnd, &s.config, &now);
                        }
                    });
                }
                IDC_CHK_SECONDS => {
                    let checked = SendMessageW(lparam as HWND, BM_GETCHECK, 0, 0) != 0;
                    STATE.with(|cell| {
                        if let Some(s) = cell.borrow_mut().as_mut() {
                            s.config.show_seconds = checked;
                            s.config.save();
                            let now = format_time(s.config.show_seconds);
                            s.last_text = now.clone();
                            render_clock(s.clock_hwnd, &s.config, &now);
                        }
                    });
                }
                IDC_CHK_LOCK => {
                    let checked = SendMessageW(lparam as HWND, BM_GETCHECK, 0, 0) != 0;
                    let clock_hwnd = STATE.with(|cell| {
                        cell.borrow_mut().as_mut().map(|s| {
                            s.config.locked = checked;
                            s.config.save();
                            s.clock_hwnd
                        })
                    });
                    if let Some(ch) = clock_hwnd {
                        apply_lock_style(ch, checked);
                    }
                }
                IDC_CHK_STARTUP => {
                    let checked = SendMessageW(lparam as HWND, BM_GETCHECK, 0, 0) != 0;
                    startup::set_enabled(checked);
                }
                _ => {}
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let is_taskbar_created = STATE.with(|cell| {
        cell.borrow()
            .as_ref()
            .map(|s| s.wm_taskbar_created != 0 && msg == s.wm_taskbar_created)
            .unwrap_or(false)
    });

    if is_taskbar_created {
        add_tray_icon(hwnd);
        return 0;
    }

    match msg {
        WM_WINDOWPOSCHANGING => {
            let wp = lparam as *mut WINDOWPOS;
            if !wp.is_null() {
                (*wp).hwndInsertAfter = HWND_BOTTOM;
            }
            0
        }
        WM_LBUTTONDOWN => {
            let locked = STATE.with(|c| c.borrow().as_ref().map(|s| s.config.locked).unwrap_or(false));
            if !locked {
                ReleaseCapture();
                SendMessageW(hwnd, WM_NCLBUTTONDOWN, HTCAPTION as WPARAM, 0);
            }
            0
        }
        WM_EXITSIZEMOVE => {
            let mut rc: RECT = std::mem::zeroed();
            if GetWindowRect(hwnd, &mut rc) != 0 {
                STATE.with(|cell| {
                    if let Some(s) = cell.borrow_mut().as_mut() {
                        if !s.config.auto_center_x {
                            s.config.x = rc.left;
                        }
                        s.config.y = rc.top;
                        s.config.save();
                        if s.config.auto_center_x {
                            let now = format_time(s.config.show_seconds);
                            render_clock(hwnd, &s.config, &now);
                        }
                        refresh_settings_ui(s.settings_hwnd, &s.config);
                    }
                });
            }
            0
        }
        WM_RBUTTONUP => {
            show_tray_menu(hwnd);
            0
        }
        WM_TRAYICON => {
            let ev = lparam as u32;
            if ev == WM_RBUTTONUP {
                show_tray_menu(hwnd);
            } else if ev == WM_LBUTTONDBLCLK {
                open_settings_window();
            }
            0
        }
        WM_TIMER if wparam == TIMER_CLOCK => {
            STATE.with(|cell| {
                if let Some(s) = cell.borrow_mut().as_mut() {
                    let now = format_time(s.config.show_seconds);
                    if now != s.last_text {
                        s.last_text = now.clone();
                        render_clock(hwnd, &s.config, &now);
                    }
                }
            });
            0
        }
        WM_COMMAND => {
            let id = wparam & 0xFFFF;
            match id {
                ID_TRAY_SETTINGS => open_settings_window(),
                ID_TRAY_EXIT => {
                    remove_tray_icon(hwnd);
                    KillTimer(hwnd, TIMER_CLOCK);
                    PostQuitMessage(0);
                }
                _ => {}
            }
            0
        }
        WM_DESTROY => {
            remove_tray_icon(hwnd);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn main() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let mut gdiplus_token: usize = 0;
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            DebugEventCallback: 0,
            SuppressBackgroundThread: 0,
            SuppressExternalCodecs: 0,
        };
        GdiplusStartup(&mut gdiplus_token, &input, std::ptr::null_mut());

        let mut config = Config::load();
        let (w, h) = calc_window_size(&config);
        if config.x < 0 {
            let sw = GetSystemMetrics(SM_CXSCREEN);
            let sh = GetSystemMetrics(SM_CYSCREEN);
            config.x = (sw - w) / 2;
            config.y = (sh - h) / 4;
            config.save();
        }

        let hinstance = GetModuleHandleW(std::ptr::null());
        let wm_taskbar_created = RegisterWindowMessageW(to_wide("TaskbarCreated").as_ptr());

        // Register clock window class
        let class_name = to_wide("RustyClock_WindowClass");
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: std::ptr::null_mut(),
            hCursor: std::ptr::null_mut(),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class_name.as_ptr(),
        };
        RegisterClassW(&wc);

        // Register settings window class
        let settings_cls = to_wide("RustyClock_SettingsClass");
        let app_icon = LoadIconW(hinstance, 1 as *const u16);
        let swc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(settings_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: app_icon,
            hCursor: std::ptr::null_mut(),
            hbrBackground: (COLOR_WINDOW + 1) as _,
            lpszMenuName: std::ptr::null(),
            lpszClassName: settings_cls.as_ptr(),
        };
        RegisterClassW(&swc);

        let ui_font_name = to_wide("Segoe UI");
        let ui_font = CreateFontW(
            -15,
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            CLEARTYPE_QUALITY as u32,
            (DEFAULT_PITCH | FF_DONTCARE) as u32,
            ui_font_name.as_ptr(),
        );

        let mut ex_style = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        if config.locked {
            ex_style |= WS_EX_TRANSPARENT;
        }

        let hwnd = CreateWindowExW(
            ex_style,
            class_name.as_ptr(),
            to_wide("RustyClock").as_ptr(),
            WS_POPUP,
            effective_x(&config, w),
            config.y,
            w,
            h,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinstance,
            std::ptr::null(),
        );

        if hwnd.is_null() {
            GdiplusShutdown(gdiplus_token);
            return;
        }

        let initial_text = format_time(config.show_seconds);
        render_clock(hwnd, &config, &initial_text);
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetWindowPos(hwnd, HWND_BOTTOM, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);

        STATE.with(|cell| {
            *cell.borrow_mut() = Some(AppState {
                clock_hwnd: hwnd,
                settings_hwnd: std::ptr::null_mut(),
                ui_font,
                config,
                last_text: initial_text,
                wm_taskbar_created,
            });
        });

        add_tray_icon(hwnd);
        SetTimer(hwnd, TIMER_CLOCK, 500, None);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        if !ui_font.is_null() {
            DeleteObject(ui_font as _);
        }
        GdiplusShutdown(gdiplus_token);
    }
}
