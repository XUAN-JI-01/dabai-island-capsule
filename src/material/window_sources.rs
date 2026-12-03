//! Select only the visible parts of windows below the island. WGC targets those
//! HWNDs individually; nobody's capture of the monitor has to omit our window.
use super::{Duration, Instant, ScreenRect};
use windows::Win32::Foundation::E_ACCESSDENIED;
use windows::{
    core::{factory, Interface, PCWSTR},
    Graphics::{
        Capture::{Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession},
        DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat},
        SizeInt32,
    },
    Win32::{
        Foundation::{BOOL, E_FAIL, HMODULE, HWND, LPARAM, POINT, RECT, RPC_E_CHANGED_MODE, S_OK},
        Graphics::{
            Direct3D::D3D_DRIVER_TYPE_HARDWARE,
            Direct3D11::*,
            Dwm::*,
            Dxgi::{Common::*, IDXGIDevice},
            Gdi::*,
        },
        System::WinRT::{
            Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess},
            Graphics::Capture::IGraphicsCaptureItemInterop,
            RoInitialize, RoUninitialize, RO_INIT_SINGLETHREADED,
        },
        UI::WindowsAndMessaging::*,
    },
};

const WINDOW_LIMIT: usize = 4;
const MAX_POOL_PIXELS: i64 = 12_000_000;

struct Area {
    hwnd: HWND,
    owner: u32,
    bounds: ScreenRect,
    system_bounds: ScreenRect,
    tiles: Vec<ScreenRect>,
    sample: bool,
}

fn bounds(hwnd: HWND) -> Option<(ScreenRect, ScreenRect)> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut r).ok()? };
    let full = ScreenRect::native(r)?;
    let mut visible = RECT::default();
    let framed = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&mut visible as *mut RECT).cast(),
            size_of::<RECT>() as u32,
        )
    }
    .ok()
    .and_then(|_| ScreenRect::native(visible))
    .unwrap_or(full);
    Some((framed, full))
}

fn can_sample(hwnd: HWND) -> bool {
    let mut policy = 0;
    // WGC enforces the source application's capture policy. An explicitly protected
    // window reserves its visible area even if we receive no pixels from it.
    let _ = unsafe { GetWindowDisplayAffinity(hwnd, &mut policy) };
    policy == 0
}

fn invisible_layer(hwnd: HWND) -> bool {
    let style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
    if style & WS_EX_LAYERED.0 == 0 {
        return false;
    }
    let mut opacity = 255;
    let mut flags = LAYERED_WINDOW_ATTRIBUTES_FLAGS::default();
    unsafe { GetLayeredWindowAttributes(hwnd, None, Some(&mut opacity), Some(&mut flags)) }.is_ok()
        && flags.contains(LWA_ALPHA)
        && opacity == 0
}

fn visible_behind(
    island: HWND,
    omissions: &[Option<HWND>; 4],
    rect: ScreenRect,
) -> (Vec<Area>, Vec<ScreenRect>) {
    let mut slots = Vec::new();
    let mut uncovered = vec![rect];
    let mut cursor = island;
    let mut seen = Vec::new();
    while !uncovered.is_empty() && seen.len() < 512 {
        let Ok(hwnd) = (unsafe { GetWindow(cursor, GW_HWNDNEXT) }) else {
            break;
        };
        if seen.contains(&hwnd) {
            break;
        }
        seen.push(hwnd);
        cursor = hwnd;
        if !unsafe { IsWindowVisible(hwnd) }.as_bool() || unsafe { IsIconic(hwnd) }.as_bool() {
            continue;
        }
        if omissions.contains(&Some(hwnd)) {
            continue;
        }
        let Some((framed, full)) = bounds(hwnd) else {
            continue;
        };
        let tiles: Vec<_> = uncovered
            .iter()
            .filter_map(|part| part.intersect(framed))
            .collect();
        if tiles.is_empty() {
            continue;
        }
        let mut cloaked = 0u32;
        let _ = unsafe {
            DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED, (&mut cloaked as *mut u32).cast(), 4)
        };
        if cloaked != 0 {
            continue;
        }
        let mut class = [0u16; 64];
        let n = unsafe { GetClassNameW(hwnd, &mut class) } as usize;
        let class = String::from_utf16_lossy(&class[..n]);
        // PaintDesktop draws the shell's wallpaper into a small DIB. On desktops
        // where Explorer has a real icon view, WGC may supply its pixels as usual.
        if matches!(class.as_str(), "WorkerW" | "Progman")
            && unsafe {
                FindWindowExW(
                    hwnd,
                    None,
                    windows::core::w!("SHELLDLL_DefView"),
                    PCWSTR::null(),
                )
            }
            .is_err()
        {
            continue;
        }
        let eligible = can_sample(hwnd);
        // A wholly transparent utility overlay must not conceal all sources below it.
        if eligible && invisible_layer(hwnd) {
            continue;
        }
        let mut rest = Vec::new();
        for piece in uncovered.drain(..) {
            piece.outside(framed, &mut rest);
        }
        uncovered = rest;
        let sample = slots.iter().filter(|a: &&Area| a.sample).count() < WINDOW_LIMIT && eligible;
        let mut owner = 0u32;
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut owner));
        }
        slots.push(Area {
            hwnd,
            owner,
            bounds: framed,
            system_bounds: full,
            tiles,
            sample,
        });
    }
    (slots, uncovered)
}

struct Apartment(bool);
impl Drop for Apartment {
    fn drop(&mut self) {
        if self.0 {
            unsafe { RoUninitialize() };
        }
    }
}

struct CaptureDevice {
    d3d: ID3D11Device,
    context: ID3D11DeviceContext,
    winrt: IDirect3DDevice,
    interop: IGraphicsCaptureItemInterop,
    staging: Option<((u32, u32), ID3D11Texture2D)>,
    _apartment: Apartment,
}

fn needs_new_device(error: &windows::core::Error, device: &ID3D11Device) -> bool {
    use windows::Win32::Graphics::Dxgi::{
        DXGI_ERROR_DEVICE_HUNG, DXGI_ERROR_DEVICE_REMOVED, DXGI_ERROR_DEVICE_RESET,
        DXGI_ERROR_DRIVER_INTERNAL_ERROR,
    };
    matches!(
        error.code(),
        DXGI_ERROR_DEVICE_REMOVED
            | DXGI_ERROR_DEVICE_RESET
            | DXGI_ERROR_DEVICE_HUNG
            | DXGI_ERROR_DRIVER_INTERNAL_ERROR
    ) || unsafe { device.GetDeviceRemovedReason() }.is_err()
}

impl CaptureDevice {
    fn new() -> windows::core::Result<Self> {
        let initialized = match unsafe { RoInitialize(RO_INIT_SINGLETHREADED) } {
            Ok(()) => true,
            Err(e) if e.code() == RPC_E_CHANGED_MODE => false,
            Err(e) => return Err(e),
        };
        let apartment = Apartment(initialized);
        let (mut d3d, mut context) = (None, None);
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut d3d),
                None,
                Some(&mut context),
            )?
        };
        let d3d = d3d.ok_or(E_FAIL)?;
        let dxgi: IDXGIDevice = d3d.cast()?;
        let winrt = unsafe { CreateDirect3D11DeviceFromDXGIDevice(&dxgi)? }.cast()?;
        Ok(Self {
            d3d,
            context: context.ok_or(E_FAIL)?,
            winrt,
            interop: factory::<GraphicsCaptureItem, _>()?,
            staging: None,
            _apartment: apartment,
        })
    }
    fn copy_patch(
        &mut self,
        frame: &ID3D11Texture2D,
        relative: ScreenRect,
        bytes: &mut Vec<u8>,
    ) -> windows::core::Result<()> {
        let size = (relative.width as u32, relative.height as u32);
        let capacity = super::texture_capacity(
            [size.0, size.1],
            16_384,
            self.staging.as_ref().map(|((w, h), _)| [*w, *h]),
        );
        let allocated = (capacity[0], capacity[1]);
        if self
            .staging
            .as_ref()
            .is_none_or(|(old, _)| *old != allocated)
        {
            let desc = D3D11_TEXTURE2D_DESC {
                Width: allocated.0,
                Height: allocated.1,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Usage: D3D11_USAGE_STAGING,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                ..Default::default()
            };
            let mut texture = None;
            unsafe {
                self.d3d.CreateTexture2D(&desc, None, Some(&mut texture))?;
            }
            self.staging = Some((allocated, texture.ok_or(E_FAIL)?));
        }
        let dst = &self.staging.as_ref().unwrap().1;
        let source = D3D11_BOX {
            left: relative.x as u32,
            top: relative.y as u32,
            front: 0,
            right: relative.end_x() as u32,
            bottom: relative.end_y() as u32,
            back: 1,
        };
        super::prepare_patch(bytes, relative.data_size().ok_or(E_FAIL)?);
        let mut mapping = D3D11_MAPPED_SUBRESOURCE::default();
        unsafe {
            self.context
                .CopySubresourceRegion(dst, 0, 0, 0, 0, frame, 0, Some(&source));
            self.context
                .Map(dst, 0, D3D11_MAP_READ, 0, Some(&mut mapping))?;
            let row = relative.stride();
            let pitch = mapping.RowPitch as usize;
            let valid = !mapping.pData.is_null() && pitch >= row;
            if valid {
                for (index, dest) in bytes.chunks_exact_mut(row).enumerate() {
                    let source = std::slice::from_raw_parts(
                        mapping.pData.cast::<u8>().add(index * pitch),
                        row,
                    );
                    dest.copy_from_slice(source);
                }
            }
            self.context.Unmap(dst, 0);
            if !valid {
                return Err(E_FAIL.into());
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct FrameWatch {
    opened: Instant,
    fresh: Option<Instant>,
}
impl FrameWatch {
    fn new(now: Instant) -> Self {
        Self {
            opened: now,
            fresh: None,
        }
    }
    fn overdue(&self, now: Instant) -> bool {
        match self.fresh {
            // Static WGC targets legitimately produce no dirty frames. Periodically
            // refresh that session, with its still-valid sample bridging the change.
            Some(last) => now.saturating_duration_since(last) >= Duration::from_secs(45),
            None => now.saturating_duration_since(self.opened) >= Duration::from_secs(2),
        }
    }
}

struct WindowFrames {
    watch: FrameWatch,
    session: GraphicsCaptureSession,
    pool: Direct3D11CaptureFramePool,
    // The WGC target remains alive until its session is closed.
    _item: GraphicsCaptureItem,
    natural: (i32, i32),
    capacity: SizeInt32,
    patch: Option<ScreenRect>,
    pixels: Vec<u8>,
}

fn extent(source: ScreenRect, desktop: ScreenRect, natural: SizeInt32) -> Option<SizeInt32> {
    let visible = source.intersect(desktop)?;
    // WGC always anchors a frame pool at the source's top-left. It accepts a
    // smaller extent and clips there. A 4K window behind a top-docked island
    // therefore has no reason to allocate two full-monitor frames.
    let round = |n: i32, limit: i32| (((n + 127) / 128) * 128).min(limit);
    let width = round(visible.end_x() - source.x, natural.Width);
    let height = round(visible.end_y() - source.y, natural.Height);
    (width > 0 && height > 0 && i64::from(width) * i64::from(height) <= MAX_POOL_PIXELS).then_some(
        SizeInt32 {
            Width: width,
            Height: height,
        },
    )
}

impl WindowFrames {
    fn open(
        device: &CaptureDevice,
        area: &Area,
        desktop: ScreenRect,
    ) -> windows::core::Result<Self> {
        let item: GraphicsCaptureItem = unsafe { device.interop.CreateForWindow(area.hwnd)? };
        let natural = item.Size()?;
        let original = if (area.system_bounds.width, area.system_bounds.height)
            == (natural.Width, natural.Height)
        {
            area.system_bounds
        } else {
            area.bounds
        };
        let capacity = extent(original, desktop, natural).ok_or(E_FAIL)?;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
            &device.winrt,
            DirectXPixelFormat::B8G8R8A8UIntNormalized,
            2,
            capacity,
        )?;
        let session = pool.CreateCaptureSession(&item)?;
        let frames = Self {
            watch: FrameWatch::new(Instant::now()),
            _item: item,
            pool,
            session,
            natural: (natural.Width, natural.Height),
            capacity,
            patch: None,
            pixels: Vec::new(),
        };
        let _ = frames.session.SetIsCursorCaptureEnabled(false);
        // A material does not have a reason to put yellow capture outlines on ordinary windows.
        frames.session.SetIsBorderRequired(false)?;
        frames.session.StartCapture()?;
        Ok(frames)
    }

    fn read(
        &mut self,
        device: &mut CaptureDevice,
        area: &Area,
        canvas: ScreenRect,
    ) -> windows::core::Result<Option<ScreenRect>> {
        let bounds = if (area.system_bounds.width, area.system_bounds.height) == self.natural {
            area.system_bounds
        } else {
            area.bounds
        };
        let Some(crop) = canvas.intersect(bounds) else {
            return Ok(None);
        };
        let source_rect = ScreenRect {
            x: crop.x - bounds.x,
            y: crop.y - bounds.y,
            ..crop
        };
        let natural = SizeInt32 {
            Width: self.natural.0,
            Height: self.natural.1,
        };
        let needed = extent(bounds, canvas, natural).ok_or(E_FAIL)?;
        if needed.Width > self.capacity.Width || needed.Height > self.capacity.Height {
            self.pool.Recreate(
                &device.winrt,
                DirectXPixelFormat::B8G8R8A8UIntNormalized,
                2,
                needed,
            )?;
            self.capacity = needed;
            self.patch = None;
        }
        let mut fresh = false;
        for _ in 0..2 {
            let frame = match self.pool.TryGetNextFrame() {
                Ok(f) => f,
                Err(e) if e.code() == S_OK => break,
                Err(e) => return Err(e),
            };
            let size = frame.ContentSize()?;
            if (size.Width, size.Height) != self.natural {
                let _ = frame.Close();
                return Err(E_FAIL.into());
            }
            let access: IDirect3DDxgiInterfaceAccess = frame.Surface()?.cast()?;
            let texture = unsafe { access.GetInterface::<ID3D11Texture2D>()? };
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            unsafe {
                texture.GetDesc(&mut desc);
            }
            // Copy the tiny CPU patch before returning the capture buffer to its pool.
            // Reusing a WGC texture after closing its frame can yield torn pixels.
            if source_rect.end_x() <= desc.Width as i32 && source_rect.end_y() <= desc.Height as i32
            {
                device.copy_patch(&texture, source_rect, &mut self.pixels)?;
                self.patch = Some(source_rect);
                fresh = true;
                self.watch.fresh = Some(Instant::now());
            }
            frame.Close()?;
        }
        if !fresh && self.patch != Some(source_rect) {
            // The next frame must have the new origin even on a perfectly still window.
            if self.patch.is_some() {
                self.pool.Recreate(
                    &device.winrt,
                    DirectXPixelFormat::B8G8R8A8UIntNormalized,
                    2,
                    self.capacity,
                )?;
            }
            self.patch = Some(source_rect);
            self.pixels.clear();
        }
        Ok(
            (self.patch == Some(source_rect) && self.pixels.len() == crop.data_size().unwrap_or(0))
                .then_some(crop),
        )
    }
}
impl Drop for WindowFrames {
    fn drop(&mut self) {
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}

// One previously displayed source patch can bridge session startup. Its pixels
// are reusable only at the same source geometry and on the same visible desktop.
struct HeldPatch {
    bounds: ScreenRect,
    canvas: ScreenRect,
    rect: ScreenRect,
    until: Instant,
    pixels: Vec<u8>,
}
struct Slot {
    id: HWND,
    owner: u32,
    frames: Option<WindowFrames>,
    held: Option<HeldPatch>,
    last: Option<(ScreenRect, ScreenRect, ScreenRect)>,
    retry: Instant,
    failures: u8,
}
impl Slot {
    fn failed(&mut self, now: Instant, permission_denied: bool) {
        if permission_denied {
            self.last = None;
            self.held = None;
        } else if let (Some((bounds, canvas, rect)), Some(frames)) =
            (self.last.take(), self.frames.as_mut())
        {
            if frames.pixels.len() == rect.data_size().unwrap_or(0) && frames.watch.fresh.is_some()
            {
                self.held = Some(HeldPatch {
                    bounds,
                    canvas,
                    rect,
                    until: now + Duration::from_secs(2),
                    pixels: std::mem::take(&mut frames.pixels),
                });
            }
        }
        self.frames = None;
        let millis = 300u64 << self.failures.min(5);
        self.retry = now + Duration::from_millis(millis);
        self.failures = self.failures.saturating_add(1);
    }
}
#[derive(Default)]
pub(super) struct WindowsBehind {
    slots: Vec<Slot>,
    device: Option<CaptureDevice>,
    device_retry: Option<Instant>,
    device_failures: u8,
    wallpaper: Option<(ScreenRect, Instant, Vec<u8>)>,
    sampled_window: bool,
}

fn copy_tiles(
    from: ScreenRect,
    pixels: &[u8],
    to: ScreenRect,
    target: &mut [u8],
    tiles: &[ScreenRect],
) {
    for tile in tiles
        .iter()
        .filter_map(|tile| tile.intersect(from).and_then(|r| r.intersect(to)))
    {
        for y in tile.y..tile.end_y() {
            let src = from.pixel_offset(tile.x, y);
            let dst = to.pixel_offset(tile.x, y);
            target[dst..dst + tile.stride()].copy_from_slice(&pixels[src..src + tile.stride()]);
        }
    }
}

impl WindowsBehind {
    pub(super) fn paint(
        &mut self,
        island: HWND,
        omissions: &[Option<HWND>; 4],
        canvas: ScreenRect,
        pixels: &mut [u8],
        now: Instant,
    ) {
        let (areas, paper) = visible_behind(island, omissions, canvas);
        self.slots.retain(|s| {
            areas
                .iter()
                .any(|a| a.sample && a.hwnd == s.id && a.owner == s.owner)
        });
        if !paper.is_empty() {
            if self
                .wallpaper
                .as_ref()
                .is_none_or(|(rect, next, _)| *rect != canvas || *next <= now)
            {
                self.wallpaper =
                    draw_wallpaper(canvas).map(|p| (canvas, now + Duration::from_secs(1), p));
            }
            if let Some((from, _, data)) = &self.wallpaper {
                copy_tiles(*from, data, canvas, pixels, &paper);
            }
        } else {
            self.wallpaper = None;
        }
        if areas.iter().all(|area| !area.sample) {
            self.device = None;
            return;
        }
        if self.device.is_none() && self.device_retry.is_none_or(|t| t <= now) {
            self.device = CaptureDevice::new().ok();
            self.device_retry = self.device.is_none().then(|| {
                let seconds = (1u64 << self.device_failures.min(5)).min(30);
                self.device_failures = self.device_failures.saturating_add(1);
                now + Duration::from_secs(seconds)
            });
        }
        let Some(device) = &mut self.device else {
            return;
        };
        let mut lost = false;
        for area in areas.iter().filter(|a| a.sample) {
            let idx = self
                .slots
                .iter()
                .position(|s| s.id == area.hwnd)
                .unwrap_or_else(|| {
                    self.slots.push(Slot {
                        id: area.hwnd,
                        owner: area.owner,
                        frames: None,
                        held: None,
                        last: None,
                        retry: now,
                        failures: 0,
                    });
                    self.slots.len() - 1
                });
            let slot = &mut self.slots[idx];
            if slot
                .held
                .as_ref()
                .is_some_and(|p| p.until <= now || p.bounds != area.bounds || p.canvas != canvas)
            {
                slot.held = None;
            }
            if slot.frames.is_none() && slot.retry <= now {
                match WindowFrames::open(device, area, canvas) {
                    Ok(frames) => slot.frames = Some(frames),
                    Err(error) => {
                        slot.failed(now, error.code() == E_ACCESSDENIED);
                        lost |= needs_new_device(&error, &device.d3d);
                    }
                }
            }
            if let Some(frames) = &mut slot.frames {
                match frames.read(device, area, canvas) {
                    Ok(patch) => {
                        if let Some(rect) = patch {
                            copy_tiles(rect, &frames.pixels, canvas, pixels, &area.tiles);
                            slot.last = Some((area.bounds, canvas, rect));
                            slot.held = None;
                            slot.failures = 0;
                            self.device_failures = 0;
                            if !self.sampled_window {
                                self.sampled_window = true;
                                super::super::log("已收到窗口折射取样");
                            }
                        }
                        if frames.watch.overdue(now) {
                            slot.failed(now, false);
                            lost |= unsafe { device.d3d.GetDeviceRemovedReason() }.is_err();
                        }
                    }
                    Err(error) => {
                        slot.failed(now, error.code() == E_ACCESSDENIED);
                        lost |= needs_new_device(&error, &device.d3d);
                    }
                }
            }
            if let Some(patch) = &slot.held {
                if patch.bounds == area.bounds && patch.canvas == canvas && patch.until > now {
                    copy_tiles(patch.rect, &patch.pixels, canvas, pixels, &area.tiles);
                }
            }
        }
        if lost {
            // A new WGC session on a removed D3D11 device will never produce a frame.
            self.slots.clear();
            self.device = None;
            let seconds = (1u64 << self.device_failures.min(5)).min(30);
            self.device_failures = self.device_failures.saturating_add(1);
            self.device_retry = Some(now + Duration::from_secs(seconds));
        }
    }
}

fn draw_wallpaper(rect: ScreenRect) -> Option<Vec<u8>> {
    // Paint only wallpaper, never the screen DC. This also works on a desktop
    // without Explorer, and neither a captured island nor private app content can appear here.
    let len = rect.data_size()?;
    unsafe {
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            return None;
        }
        let mut bits = std::ptr::null_mut();
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: rect.width,
                biHeight: -rect.height,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, None, 0);
        let output = if let Ok(bmp) = bitmap {
            let previous = SelectObject(dc, bmp);
            let _ = SetViewportOrgEx(dc, -rect.x, -rect.y, None);
            let ok = PaintDesktop(dc).as_bool();
            let _ = GdiFlush();
            let bytes = if ok && !bits.is_null() {
                let mut out = std::slice::from_raw_parts(bits.cast::<u8>(), len).to_vec();
                for item in out.chunks_exact_mut(4) {
                    item[3] = 255
                }
                Some(out)
            } else {
                None
            };
            let _ = SelectObject(dc, previous);
            let _ = DeleteObject(bmp);
            bytes
        } else {
            None
        };
        let _ = DeleteDC(dc);
        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn silent_first_frame_and_quiescent_windows_have_distinct_recovery_deadlines() {
        let now = Instant::now();
        let mut watch = FrameWatch::new(now);
        assert!(!watch.overdue(now + Duration::from_secs(1)));
        assert!(watch.overdue(now + Duration::from_secs(2)));
        watch.fresh = Some(now + Duration::from_secs(3));
        assert!(!watch.overdue(now + Duration::from_secs(40)));
        assert!(watch.overdue(now + Duration::from_secs(48)));
    }
    #[test]
    fn permission_revocation_purges_visible_cached_pixels_before_restarting() {
        let now = Instant::now();
        let area = ScreenRect::edges(0, 0, 4, 2).unwrap();
        let mut slot = Slot {
            id: HWND::default(),
            owner: 0,
            frames: None,
            held: Some(HeldPatch {
                bounds: area,
                canvas: area,
                rect: area,
                until: now + Duration::from_secs(1),
                pixels: vec![255; 32],
            }),
            last: Some((area, area, area)),
            retry: now,
            failures: 0,
        };
        slot.failed(now, true);
        assert!(slot.held.is_none() && slot.last.is_none() && slot.retry > now);
    }
    #[test]
    fn top_docked_glass_does_not_allocate_full_4k_frames() {
        let monitor = ScreenRect::edges(0, 0, 3840, 2160).unwrap();
        let capsule = ScreenRect::edges(1450, 2, 2012, 66).unwrap();
        let size = extent(
            monitor,
            capsule,
            SizeInt32 {
                Width: 3840,
                Height: 2160,
            },
        )
        .unwrap();
        assert_eq!((size.Width, size.Height), (2048, 128));
    }
    #[test]
    fn a_protected_overlapping_window_reserves_its_fragment() {
        let a = ScreenRect::edges(-10, 40, -4, 43).unwrap();
        let b = ScreenRect::edges(-8, 41, -7, 42).unwrap();
        let mut fragments = Vec::new();
        a.outside(b, &mut fragments);
        let mut out = vec![0; a.data_size().unwrap()];
        copy_tiles(a, &vec![255; out.len()], a, &mut out, &fragments);
        let at = a.pixel_offset(-8, 41);
        assert_eq!(&out[at..at + 4], &[0; 4]);
        assert_eq!(out.iter().filter(|&&v| v == 0).count(), 4);
    }
}
