#![allow(unsafe_op_in_unsafe_fn)]
#![windows_subsystem = "windows"]
mod agents;
mod app;
mod draw;
use agents::*;
use app::*;
use draw::*;
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    fs,
    path::PathBuf,
    ptr::{null, null_mut},
    sync::{
        atomic::Ordering,
        mpsc::{Receiver, Sender},
    },
    thread,
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{DataExchange::*, LibraryLoader::*, Memory::*, Threading::*},
    UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
unsafe fn read_text(h: HWND) -> String {
    let n = GetWindowTextLengthW(h) + 1;
    let mut b = vec![0; n as usize];
    let len = GetWindowTextW(h, b.as_mut_ptr(), n);
    String::from_utf16_lossy(&b[..len as usize])
}
thread_local! {static MINI:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};static ROOM:RefCell<Option<Room>>=const{RefCell::new(None)};}
unsafe fn drops(h: HDROP) -> Vec<PathBuf> {
    let mut v = vec![];
    for i in 0..DragQueryFileW(h, u32::MAX, null_mut(), 0) {
        let len = DragQueryFileW(h, i, null_mut(), 0);
        let mut b = vec![0; len as usize + 1];
        DragQueryFileW(h, i, b.as_mut_ptr(), len + 1);
        v.push(PathBuf::from(String::from_utf16_lossy(&b[..len as usize])))
    }
    v
}
unsafe fn clipboard(h: HWND) -> bool {
    if OpenClipboard(h) == 0 {
        return false;
    }
    let mut files = vec![];
    if IsClipboardFormatAvailable(15) != 0 {
        let d = GetClipboardData(15);
        if !d.is_null() {
            files = drops(d)
        }
    } else if IsClipboardFormatAvailable(8) != 0 && IsClipboardFormatAvailable(13) == 0 {
        let d = GetClipboardData(8);
        let len = GlobalSize(d);
        let ptr = GlobalLock(d);
        if !ptr.is_null() && len >= 40 && len < 100_000_000 {
            let bytes = std::slice::from_raw_parts(ptr.cast::<u8>(), len);
            let mut bmp = vec![0u8; 14];
            bmp[..2].copy_from_slice(b"BM");
            bmp[2..6].copy_from_slice(&((len + 14) as u32).to_le_bytes());
            let offset = u32::from_le_bytes(bytes[..4].try_into().unwrap()).saturating_add(14);
            bmp[10..14].copy_from_slice(&offset.to_le_bytes());
            bmp.extend_from_slice(bytes);
            let dest = folder("APPDATA").join("NookNative/Pasted files");
            let _ = fs::create_dir_all(&dest);
            let f = dest.join(format!("paste-{}.bmp", row("", "", "")["time"]));
            if fs::write(&f, bmp).is_ok() {
                files.push(f)
            }
        }
        if !ptr.is_null() {
            GlobalUnlock(d);
        }
    }
    CloseClipboard();
    if files.is_empty() {
        return false;
    }
    ROOM.with_borrow(|r| {
        if let Some(r) = r {
            let _ = r.tx.send(Event::Files(files));
        }
    });
    true
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: usize, l: isize) -> isize {
    match m {
        WM_GETMINMAXINFO => {
            (*(l as *mut MINMAXINFO)).ptMinTrackSize = if MINI.get() {
                POINT { x: 392, y: 234 }
            } else {
                POINT { x: 1035, y: 680 }
            };
            return 0;
        }
        WM_ERASEBKGND => return 1,
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
            let dc = w as HDC;
            let color = rgb(if m == WM_CTLCOLOREDIT {
                0x2a2935
            } else {
                0x211f2a
            });
            SetTextColor(dc, rgb(0xfff5e9));
            SetBkColor(dc, color);
            SetDCBrushColor(dc, color);
            return GetStockObject(DC_BRUSH) as isize;
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            return 0;
        }
        _ => {}
    }
    let handled = ROOM.with(|cell| {
        let Ok(mut guard) = cell.try_borrow_mut() else {
            return false;
        };
        let Some(a) = guard.as_mut() else {
            return false;
        };
        let x = l as i16 as i32;
        let y = (l >> 16) as i16 as i32;
        match m {
            WM_PAINT => {
                a.last_paint = Instant::now();
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(h, &mut ps);
                a.paint(dc);
                EndPaint(h, &ps);
            }
            WM_SIZE => {
                if w != SIZE_MINIMIZED as usize {
                    a.resize()
                }
            }
            WM_TIMER => {
                a.events();
                if IsIconic(h) == 0 {
                    let active = GetForegroundWindow() == h;
                    let interval = if a.widget_mode {
                        if a.busy { 160 } else { 850 }
                    } else if a.wobble.0 < 6 && a.wobble.1.elapsed().as_millis() < 650 {
                        30
                    } else if a.page >= 2 || a.option(4) == 2 || !active {
                        if a.busy || a.page == 1 { 1000 } else { 60000 }
                    } else if a.option(4) == 1 {
                        48
                    } else if a.page == 1 {
                        135
                    } else {
                        180
                    };
                    if a.last_paint.elapsed().as_millis() >= interval {
                        InvalidateRect(h, null(), 0);
                    }
                }
            }
            WM_COMMAND if (w >> 16) == EN_CHANGE as usize => {
                let r = rect(a.side(), a.h - 207, a.w - a.side(), 54);
                InvalidateRect(h, &r, 0);
            }
            WM_SETCURSOR if l as u16 == 1 => {
                let mut pt = POINT::default();
                GetCursorPos(&mut pt);
                ScreenToClient(h, &mut pt);
                if a.hits.iter().any(|(_, r)| inside(*r, pt.x, pt.y)) {
                    SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                } else {
                    SetCursor(LoadCursorW(null_mut(), IDC_ARROW));
                }
            }
            WM_DROPFILES => {
                let _ = a.tx.send(Event::Files(drops(w as HDROP)));
                DragFinish(w as HDROP);
            }
            WM_LBUTTONDOWN => {
                if let Some(&(id, _)) = a.hits.iter().rev().find(|(_, r)| inside(*r, x, y)) {
                    if (40..46).contains(&id) {
                        let j = id - 40;
                        a.drag = Some((j, x - a.offset[j].0, y - a.offset[j].1));
                        SetCapture(h);
                    } else {
                        a.action(id)
                    }
                }
            }
            WM_MOUSEMOVE => {
                if let Some((j, dx, dy)) = a.drag {
                    a.offset[j] = (x - dx, y - dy);
                    InvalidateRect(h, null(), 0);
                }
            }
            WM_LBUTTONUP | WM_CAPTURECHANGED => {
                if let Some((j, _, _)) = a.drag.take() {
                    a.wobble = (j, Instant::now());
                    ReleaseCapture();
                    a.save();
                }
            }
            WM_CLOSE => {
                if a.busy {
                    a.stop.store(true, Ordering::Relaxed);
                    a.status = "Stopping. Close again when ready.".into();
                } else {
                    return false;
                }
            }
            _ => return false,
        }
        true
    });
    if handled {
        0
    } else {
        DefWindowProcW(h, m, w, l)
    }
}
fn main() {
    unsafe {
        let mutex = CreateMutexW(null(), 0, wide("Local\\NookNativeRoom").as_ptr());
        let title = wide("Nook • Native room");
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let h = FindWindowW(null(), title.as_ptr());
            if !h.is_null() {
                ShowWindow(h, SW_RESTORE);
                SetForegroundWindow(h);
            }
            return;
        }
        let inst = GetModuleHandleW(null());
        let cls = wide("NookNativeWindow");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(proc),
            hInstance: inst,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hIcon: LoadIconW(inst, 1 as _),
            lpszClassName: cls.as_ptr(),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let w = 1300.min(GetSystemMetrics(SM_CXSCREEN) - 32);
        let height = 835.min(GetSystemMetrics(SM_CYSCREEN) - 80);
        let h = CreateWindowExW(
            WS_EX_ACCEPTFILES,
            cls.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            (GetSystemMetrics(SM_CXSCREEN) - w) / 2,
            20,
            w,
            height,
            null_mut(),
            null_mut(),
            inst,
            null(),
        );
        if h.is_null() {
            return;
        }
        let font = font(16, false);
        let edit = |ro: bool| {
            let e = CreateWindowExW(
                0,
                wide("EDIT").as_ptr(),
                null(),
                WS_CHILD
                    | WS_VISIBLE
                    | WS_VSCROLL
                    | ES_MULTILINE as u32
                    | ES_AUTOVSCROLL as u32
                    | if ro {
                        ES_READONLY as u32
                    } else {
                        ES_WANTRETURN as u32
                    },
                0,
                0,
                10,
                10,
                h,
                null_mut(),
                inst,
                null(),
            );
            SendMessageW(e, WM_SETFONT, font as usize, 1);
            SendMessageW(e, 197, 0x7ffffffe, 0);
            e
        };
        let input = edit(false);
        let log = edit(true);
        let room = Room::new(h, input, log);
        let tx = room.tx.clone();
        ROOM.with(|cell| cell.replace(Some(room)));
        SetTimer(h, 1, 40, None);
        ShowWindow(h, SW_SHOW);
        UpdateWindow(h);
        SetFocus(input);
        scan(tx);
        let mut msg = MSG::default();
        let mut old = RECT::default();
        let mut was_max = false;
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.hwnd == h && msg.message == WM_APP + 9 {
                let mini = !MINI.get();
                MINI.set(mini);
                if mini {
                    was_max = IsZoomed(h) != 0;
                    if was_max {
                        ShowWindow(h, SW_RESTORE);
                    }
                    GetWindowRect(h, &mut old);
                }
                ROOM.with_borrow_mut(|v| {
                    if let Some(a) = v {
                        a.widget_mode = mini;
                        a.hits.clear();
                    }
                });
                if mini {
                    ShowWindow(input, SW_HIDE);
                    ShowWindow(log, SW_HIDE);
                    let mut work = RECT::default();
                    SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut work as *mut RECT).cast(), 0);
                    SetWindowPos(
                        h,
                        HWND_TOPMOST,
                        work.right - 462,
                        work.bottom - 273,
                        440,
                        250,
                        SWP_SHOWWINDOW,
                    );
                } else {
                    SetWindowPos(
                        h,
                        HWND_NOTOPMOST,
                        old.left,
                        old.top,
                        old.right - old.left,
                        old.bottom - old.top,
                        SWP_SHOWWINDOW,
                    );
                    if was_max {
                        ShowWindow(h, SW_MAXIMIZE);
                    }
                    ShowWindow(input, SW_SHOW);
                    ROOM.with_borrow(|v| {
                        if let Some(a) = v {
                            a.refresh()
                        }
                    });
                    SetFocus(input);
                }
                InvalidateRect(h, null(), 0);
                continue;
            }
            if msg.hwnd == input && msg.message == WM_KEYDOWN {
                let ctrl = GetKeyState(VK_CONTROL as i32) < 0;
                if msg.wParam == 13 && GetKeyState(VK_SHIFT as i32) >= 0 {
                    ROOM.with_borrow_mut(|r| {
                        if let Some(a) = r {
                            if !a.busy {
                                a.action(11)
                            }
                        }
                    });
                    continue;
                }
                if ctrl && msg.wParam == 65 {
                    SendMessageW(input, 177, 0, -1);
                    continue;
                }
                if ctrl && msg.wParam == 86 && clipboard(h) {
                    continue;
                }
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        DeleteObject(font);
        CloseHandle(mutex);
    }
}
#[test]
fn native_editor_round_trip() {
    unsafe {
        let h = CreateWindowExW(
            0,
            wide("EDIT").as_ptr(),
            null(),
            WS_POPUP | ES_MULTILINE as u32 | ES_AUTOVSCROLL as u32,
            0,
            0,
            400,
            100,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!h.is_null());
        SendMessageW(h, 197, 0x7ffffffe, 0);
        let msg = "word ".repeat(220000);
        SendMessageW(h, 194, 1, wide(&msg).as_ptr() as isize);
        assert_eq!(read_text(h).len(), msg.len());
        DestroyWindow(h);
    }
}
#[cfg(test)]
#[test]
fn dashboard() {
    unsafe {
        let input = CreateWindowExW(
            0,
            wide("EDIT").as_ptr(),
            null(),
            WS_POPUP | ES_MULTILINE as u32,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        let log = CreateWindowExW(
            0,
            wide("EDIT").as_ptr(),
            null(),
            WS_CHILD | ES_MULTILINE as u32,
            0,
            0,
            1,
            1,
            input,
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        let mut a = Room::new(input, input, log);
        a.agents = [
            "Codex",
            "OpenCode",
            "Claude",
            "DeepSeek Harness",
            "Qwen",
            "Copilot",
            "Gemini",
        ]
        .iter()
        .map(|n| Agent::demo(n))
        .collect();
        a.selected = a.agents.iter().take(6).map(|a| a.name.clone()).collect();
        a.scanning = false;
        a.status = "6 seated".into();
        SetWindowTextW(a.input, wide("team draft").as_ptr());
        a.action(3000);
        assert_eq!(a.team().len(), 1);
        assert!(a.rows.is_empty());
        assert!(read_text(input).is_empty());
        SetWindowTextW(input, wide("unshared").as_ptr());
        a.action(1050);
        assert_eq!(a.team().len(), 6);
        assert_eq!(read_text(input), "team draft");
        a.action(3000);
        assert_eq!(read_text(input), "unshared");
        a.action(1050);
        SetWindowTextW(input, wide("").as_ptr());
        for i in 0..9 {
            let (w, h) = if i == 0 {
                (1280, 790)
            } else if i == 8 {
                a.widget_mode = true;
                (419, 201)
            } else {
                (1020, 637)
            };
            a.w = w;
            a.h = h;
            a.page = match i {
                1 => 0,
                2 => 2,
                3 => 3,
                _ => 1,
            };
            a.set_option(0, (i - 3i32).max(0) as usize);
            let root = GetDC(null_mut());
            let dc = CreateCompatibleDC(root);
            let mut bi = BITMAPINFO::default();
            bi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            bi.bmiHeader.biWidth = w;
            bi.bmiHeader.biHeight = -h;
            bi.bmiHeader.biPlanes = 1;
            bi.bmiHeader.biBitCount = 32;
            let mut raw = null_mut();
            let bmp = CreateDIBSection(root, &bi, DIB_RGB_COLORS, &mut raw, null_mut(), 0);
            let old = SelectObject(dc, bmp);
            let t = Instant::now();
            a.paint(dc);
            GdiFlush();
            println!("page {i} {:?}", t.elapsed());
            if std::env::var_os("NOOK_PREVIEWS").is_some() {
                let mut pixels =
                    std::slice::from_raw_parts(raw as *const u8, (w * h * 4) as usize).to_vec();
                for p in pixels.chunks_exact_mut(4) {
                    p.swap(0, 2);
                    p[3] = 255
                }
                image::save_buffer(
                    format!("page{i}.png"),
                    &pixels,
                    w as u32,
                    h as u32,
                    image::ColorType::Rgba8,
                )
                .unwrap();
            }
            if i == 8 {
                assert!(a.hits.iter().any(|(id, _)| *id == 1060))
            }
            SelectObject(dc, old);
            DeleteObject(bmp);
            DeleteDC(dc);
            ReleaseDC(null_mut(), root);
        }
        DestroyWindow(input);
    }
}
