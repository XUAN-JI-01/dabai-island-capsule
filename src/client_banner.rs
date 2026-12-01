//! Published notification bubbles only. Never activate a window to read a preview.
use super::*;
use messenger::windows::{class_name, pid_matches, window_pid};
use std::{
    cell::RefCell,
    sync::{
        atomic::{AtomicU64, AtomicU8, Ordering},
        mpsc, Arc,
    },
    time::{Duration, Instant},
};
use windows::Win32::{Foundation::RECT, Graphics::Gdi::*, UI::HiDpi::GetDpiForWindow};

pub(super) unsafe fn in_conversation_list(
    ui: &IUIAutomation,
    el: &IUIAutomationElement,
    client: Messenger,
) -> bool {
    let Ok(walker) = ui.ControlViewWalker() else {
        return false;
    };
    let mut item = el.clone();
    for _ in 0..4 {
        let Ok(parent) = walker.GetParentElement(&item) else {
            break;
        };
        let class = parent
            .CurrentClassName()
            .map(|s| s.to_string().to_ascii_lowercase())
            .unwrap_or_default();
        let id = parent
            .CurrentAutomationId()
            .map(|s| s.to_string().to_ascii_lowercase())
            .unwrap_or_default();
        let known = match client {
            Messenger::DingTalk => ["convlistitemlistview", "conversationlist", "sessionlist"]
                .iter()
                .any(|k| class.contains(k) || id == *k),
            Messenger::Wechat => [
                "sessionlist",
                "session_list",
                "chatsessionlist",
                "chat_session_list",
            ]
            .iter()
            .any(|k| class.contains(k) || id.contains(k)),
            _ => false,
        };
        if known {
            return true;
        }
        item = parent;
    }
    false
}

fn notification_class(class: &str) -> bool {
    let class = class.to_ascii_lowercase();
    [
        "notification",
        "messagetip",
        "msgnotify",
        "notifywnd",
        "toast",
        "newmsg",
    ]
    .iter()
    .any(|s| class.contains(s))
}

unsafe fn bounds(hwnd: HWND) -> Option<(RECT, bool)> {
    if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() || GetForegroundWindow() == hwnd
    {
        return None;
    }
    let class = class_name(hwnd);
    let named = notification_class(&class);
    let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    if !named
        && !(class.starts_with("Qt")
            || class.starts_with("StandardFrame")
            || class.starts_with("Chrome_WidgetWin"))
        || !named && ex & (WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW).0 == 0
    {
        return None;
    }
    if class.contains("TipLabel") || class.contains("DropShadow") || class.contains("Menu") {
        return None;
    }
    let mut r = RECT::default();
    GetWindowRect(hwnd, &mut r).ok()?;
    let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.;
    let width = (r.right - r.left) as f32 / scale;
    let height = (r.bottom - r.top) as f32 / scale;
    if !(160.0..=680.).contains(&width) || !(36.0..=280.).contains(&height) || width < height * 1.15
    {
        return None;
    }
    let mut monitor = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if !GetMonitorInfoW(
        MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST),
        &mut monitor,
    )
    .as_bool()
    {
        return None;
    }
    let m = monitor.rcWork;
    let edge = (r.right - m.right).abs().min((r.left - m.left).abs()) as f32 / scale;
    if !named && edge > 96.0 {
        return None;
    }
    Some((r, named))
}

fn parse(
    lines: impl IntoIterator<Item = String>,
    client: Messenger,
    identified: bool,
) -> Option<(String, String)> {
    let mut identified = identified;
    let mut values = Vec::new();
    for line in lines {
        for raw in line.lines() {
            let s = raw.trim();
            if s.is_empty() || s.len() > 4096 {
                continue;
            }
            let compact: String = s.chars().filter(|c| !c.is_whitespace()).collect();
            if client
                .adapter()
                .display_names
                .iter()
                .any(|n| compact.eq_ignore_ascii_case(n))
                || [
                    "新消息通知",
                    "消息通知",
                    "新消息提醒",
                    "New message notification",
                ]
                .contains(&s)
            {
                identified = true;
                continue;
            }
            if [
                "关闭",
                "忽略",
                "回复",
                "查看",
                "打开",
                "稍后",
                "标为已读",
                "关闭通知",
                "Close",
                "Reply",
                "Open",
                "×",
                "…",
            ]
            .contains(&s)
                || chrono::NaiveTime::parse_from_str(s, "%H:%M").is_ok()
            {
                continue;
            }
            if crate::capsule_desk::placeholder(s) {
                return None;
            }
            if values.last().is_none_or(|v: &String| v != s) {
                values.push(s.to_owned());
            }
        }
    }
    if !identified || values.is_empty() {
        return None;
    }
    if values.len() == 1 {
        let line = values.pop()?;
        let (name, body) = line.split_once('：').or_else(|| line.split_once(": "))?;
        return (!name.trim().is_empty() && !body.trim().is_empty())
            .then(|| (name.trim().into(), body.trim().into()));
    }
    let name = values.remove(0);
    if name.chars().count() > 90 {
        return None;
    }
    Some((name, values.join("\n")))
}

pub(super) unsafe fn read(
    ui: &IUIAutomation,
    hwnd: HWND,
    client: Messenger,
    after_flash: bool,
) -> Option<(String, String)> {
    let (rect, named) = bounds(hwnd)?;
    let root = ui.ElementFromHandle(hwnd).ok()?;
    let root_class = root
        .CurrentClassName()
        .map(|c| c.to_string())
        .unwrap_or_default();
    let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
    let mut monitor = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let corner = GetMonitorInfoW(
        MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST),
        &mut monitor,
    )
    .as_bool()
        && (rect.bottom - monitor.rcWork.bottom)
            .abs()
            .min((rect.top - monitor.rcWork.top).abs())
            < (220.0 * GetDpiForWindow(hwnd).max(96) as f32 / 96.0) as i32;
    let identified = named
        || notification_class(&root_class)
        || after_flash && corner && style & WS_EX_NOACTIVATE.0 != 0 && style & WS_EX_TOPMOST.0 != 0;
    let c = ui
        .CreatePropertyCondition(
            UIA_ControlTypePropertyId,
            &VARIANT::from(UIA_TextControlTypeId.0),
        )
        .ok()?;
    let mut texts = vec![root
        .CurrentName()
        .map(|s| s.to_string())
        .unwrap_or_default()];
    if let Ok(children) = root.FindAll(TreeScope_Descendants, &c) {
        for i in 0..children.Length().unwrap_or(0).min(30) {
            if let Ok(t) = children.GetElement(i).and_then(|e| e.CurrentName()) {
                texts.push(t.to_string());
            }
        }
    }
    if let Some(message) = parse(texts, client, identified) {
        return Some(message);
    }
    // Owner-drawn Qt bubbles can expose an empty accessibility tree. Render only that
    // small, verified window into memory; never sample the desktop or a chat transcript.
    if !IsWindowVisible(hwnd).as_bool() || IsHungAppWindow(hwnd).as_bool() {
        return None;
    }
    let mut affinity = 0;
    if GetWindowDisplayAffinity(hwnd, &mut affinity).is_ok() && affinity != 0 {
        return None;
    }
    let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
    if w > 1600 || h > 700 {
        return None;
    }
    let mut pixels = window_pixels(hwnd, w, h)?;
    // GDI may leave the alpha byte unset even when RGB contains the complete window.
    for pixel in pixels.chunks_exact_mut(4) {
        pixel[3] = 255;
    }
    parse(ocr(&pixels, w, h)?, client, identified)
}

unsafe fn window_pixels(hwnd: HWND, w: i32, h: i32) -> Option<Vec<u8>> {
    use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
    let dc = CreateCompatibleDC(None);
    if dc.is_invalid() {
        return None;
    }
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    let result = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, None, 0)
        .ok()
        .and_then(|bitmap| {
            let old = SelectObject(dc, HGDIOBJ(bitmap.0));
            let ok = PrintWindow(hwnd, dc, PRINT_WINDOW_FLAGS(2)).as_bool();
            let _ = GdiFlush();
            let pixels = (ok && !bits.is_null()).then(|| {
                std::slice::from_raw_parts(bits.cast::<u8>(), (w * h * 4) as usize).to_vec()
            });
            SelectObject(dc, old);
            let _ = DeleteObject(bitmap);
            pixels
        });
    let _ = DeleteDC(dc);
    result
}
fn ocr(pixels: &[u8], w: i32, h: i32) -> Option<Vec<String>> {
    use windows::{
        Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
        Media::Ocr::OcrEngine,
        Storage::Streams::DataWriter,
    };
    if !pixels
        .chunks_exact(4)
        .step_by(4)
        .any(|p| p[0].abs_diff(pixels[0]) > 28 || p[1].abs_diff(pixels[1]) > 28)
    {
        return None;
    }
    let engine = OcrEngine::TryCreateFromUserProfileLanguages().ok()?;
    let writer = DataWriter::new().ok()?;
    writer.WriteBytes(pixels).ok()?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
        &writer.DetachBuffer().ok()?,
        BitmapPixelFormat::Bgra8,
        w,
        h,
    )
    .ok()?;
    let result = engine.RecognizeAsync(&bitmap).ok()?.get().ok()?;
    let lines = result.Lines().ok()?;
    Some(
        (0..lines.Size().ok()?.min(18))
            .filter_map(|i| lines.GetAt(i).ok()?.Text().ok().map(|s| s.to_string()))
            .collect(),
    )
}

type Job = (isize, Instant, u64);
type Notice = (u64, Unread, String, String);
thread_local! {static EVENTS:RefCell<Option<(mpsc::SyncSender<Job>,Arc<AtomicU64>)>>=const{RefCell::new(None)};}
unsafe extern "system" fn shown(
    _: HWINEVENTHOOK,
    _: u32,
    hwnd: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    if object != 0 || child != 0 || bounds(hwnd).is_none() {
        return;
    }
    EVENTS.with(|slot| {
        if let Some((tx, epoch)) = slot.borrow().as_ref() {
            let _ = tx.try_send((
                hwnd.0 as isize,
                Instant::now(),
                epoch.load(Ordering::Acquire),
            ));
        }
    });
}
pub(crate) struct Watch {
    hook: HWINEVENTHOOK,
    mask: Arc<AtomicU8>,
    epoch: Arc<AtomicU64>,
    rx: mpsc::Receiver<Notice>,
}
impl Watch {
    pub fn start(ctx: eframe::egui::Context) -> Self {
        let (tx, jobs) = mpsc::sync_channel::<Job>(12);
        let (out, rx) = mpsc::sync_channel(16);
        let mask = Arc::new(AtomicU8::new(0));
        let allowed = mask.clone();
        let epoch = Arc::new(AtomicU64::new(0));
        let current = epoch.clone();
        EVENTS.with(|slot| *slot.borrow_mut() = Some((tx, epoch.clone())));
        let hook = unsafe {
            SetWinEventHook(
                EVENT_OBJECT_SHOW,
                EVENT_OBJECT_SHOW,
                None,
                Some(shown),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        };
        std::thread::Builder::new()
            .name("capsule-client-banners".into())
            .spawn(move || unsafe {
                use windows::Win32::System::WinRT::{
                    RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED,
                };
                if RoInitialize(RO_INIT_MULTITHREADED).is_err() {
                    return;
                }
                struct Apartment;
                impl Drop for Apartment {
                    fn drop(&mut self) {
                        unsafe {
                            RoUninitialize();
                        }
                    }
                }
                let _apartment = Apartment;
                let Ok(ui): Result<IUIAutomation, _> =
                    CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)
                else {
                    return;
                };
                if let Ok(t) = ui.cast::<IUIAutomation2>() {
                    let _ = t.SetConnectionTimeout(400);
                    let _ = t.SetTransactionTimeout(400);
                }
                let clients = [Messenger::Wechat, Messenger::DingTalk]
                    .map(|c| (c, messenger::windows::client_paths(c)));
                while let Ok((handle, at, generation)) = jobs.recv() {
                    let hwnd = HWND(handle as *mut _);
                    if generation != current.load(Ordering::Acquire)
                        || at.elapsed() > Duration::from_secs(2)
                    {
                        continue;
                    }
                    let pid = window_pid(hwnd);
                    let Some((client, _)) = clients.iter().find(|(c, paths)| {
                        allowed.load(Ordering::Acquire) & (1 << (*c as u8)) != 0
                            && pid_matches(pid, paths)
                    }) else {
                        continue;
                    };
                    // Wait for the client's first layout without occupying the UI thread.
                    for ms in [100, 240] {
                        std::thread::sleep(Duration::from_millis(ms));
                        if generation != current.load(Ordering::Acquire)
                            || window_pid(hwnd) != pid
                            || bounds(hwnd).is_none()
                        {
                            break;
                        }
                        if let Some((name, text)) = read(&ui, hwnd, *client, false) {
                            let u = Unread {
                                source: *client,
                                pid,
                                window: 0,
                            };
                            if generation == current.load(Ordering::Acquire)
                                && out.try_send((generation, u, name, text)).is_ok()
                            {
                                ctx.request_repaint();
                            }
                            break;
                        }
                    }
                }
            })
            .ok();
        Self {
            hook,
            mask,
            epoch,
            rx,
        }
    }
    pub fn set_mask(&self, mask: u8) {
        if self.mask.swap(mask, Ordering::AcqRel) != mask {
            self.discard_pending();
        }
    }
    pub fn discard_pending(&self) {
        self.epoch.fetch_add(1, Ordering::AcqRel);
        while self.rx.try_recv().is_ok() {}
    }
    pub fn drain(&self) -> Vec<(Unread, String, String)> {
        let current = self.epoch.load(Ordering::Acquire);
        self.rx
            .try_iter()
            .filter(|(generation, _, _, _)| *generation == current)
            .map(|(_, u, n, b)| (u, n, b))
            .collect()
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        self.mask.store(0, Ordering::Release);
        self.discard_pending();
        unsafe {
            let _ = UnhookWinEvent(self.hook);
        }
        EVENTS.with(|slot| slot.borrow_mut().take());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "使用本机 Windows OCR 和指定的合成通知图片"]
    fn capsule_desk_windows_ocr_reads_notification_fixture() {
        use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED};
        unsafe {
            RoInitialize(RO_INIT_MULTITHREADED).unwrap();
        }
        let file =
            std::env::var_os("DABAI_OCR_TEST_PNG").expect("path to a synthetic notification image");
        let image = image::open(file).unwrap().to_rgba8();
        let rows = ocr(image.as_raw(), image.width() as i32, image.height() as i32)
            .expect("usable on-device OCR");
        unsafe {
            RoUninitialize();
        }
        let (sender, body) = parse(rows, Messenger::Wechat, true).expect("sender and body");
        assert!(sender.contains("SAMPLE"), "sender {sender:?}");
        assert!(body.contains("523"), "body {body:?}");
    }
    #[test]
    fn verified_client_bubbles_preserve_body_and_reject_placeholders() {
        for client in [Messenger::Wechat, Messenger::DingTalk] {
            let lines = [
                client.name(),
                "设计组",
                "请确认周五的演示",
                "第二行",
                "关闭",
            ]
            .map(String::from);
            assert_eq!(
                parse(lines, client, false),
                Some(("设计组".into(), "请确认周五的演示\n第二行".into()))
            );
            assert!(parse(["设计组", "检查进度"].map(String::from), client, false).is_none());
            assert!(parse(
                [client.name(), "收到一条新消息"].map(String::from),
                client,
                true
            )
            .is_none());
        }
    }
}
