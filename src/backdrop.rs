//! Samples just outside the frosted window so its existing tint follows the desktop.
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;
use windows::Win32::Graphics::Gdi::{GetDC, GetPixel, ReleaseDC};

type Point = (i32, i32);
type Color = [f32; 3];
const INTERVAL: Duration = Duration::from_millis(1500);

#[derive(Default)]
struct Selection {
    points: Vec<Point>,
    last_color: Option<Color>,
}

pub struct Sampler {
    selection: Arc<Mutex<Selection>>,
    wake: mpsc::SyncSender<()>,
}

impl Sampler {
    pub fn start() -> Self {
        let (wake, changes) = mpsc::sync_channel(1);
        let selection = Arc::new(Mutex::new(Selection::default()));
        let reader = Arc::clone(&selection);
        let _ = std::thread::Builder::new()
            .name("dabai-desktop-tint".into())
            .spawn(move || observe(reader, changes, INTERVAL, desktop_color));
        Self { selection, wake }
    }

    pub fn set_points(&self, points: impl AsRef<[Point]>) {
        let points = points.as_ref();
        let mut selection = self.selection.lock().unwrap_or_else(|e| e.into_inner());
        let wake = selection.points.is_empty() != points.is_empty();
        if selection.points.as_slice() != points {
            selection.points.clear();
            selection.points.extend_from_slice(points);
            if wake {
                let _ = self.wake.try_send(());
            }
        }
    }

    pub fn color(&self) -> Option<[f32; 3]> {
        self.selection
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .last_color
    }
}

fn observe(
    selection: Arc<Mutex<Selection>>,
    changes: mpsc::Receiver<()>,
    period: Duration,
    mut read: impl FnMut(&[Point]) -> Option<Color>,
) {
    // Closing the only sender releases either wait immediately when the theme changes.
    let mut points = Vec::new();
    while changes.recv().is_ok() {
        loop {
            points.clone_from(&selection.lock().unwrap_or_else(|e| e.into_inner()).points);
            if points.is_empty() {
                break;
            }
            if let Some(color) = read(&points) {
                let mut current = selection.lock().unwrap_or_else(|e| e.into_inner());
                if current.points == points {
                    current.last_color = Some(color);
                }
            }
            if matches!(
                changes.recv_timeout(period),
                Err(mpsc::RecvTimeoutError::Disconnected)
            ) {
                return;
            }
        }
    }
}

fn colorref(pixel: u32) -> Option<Color> {
    if pixel == u32::MAX {
        return None;
    }
    let [r, g, b, _] = pixel.to_le_bytes();
    Some([r, g, b].map(|channel| f32::from(channel) / 255.0))
}

fn desktop_color(points: &[Point]) -> Option<Color> {
    // One desktop DC for a whole sample. Always release it on the acquiring thread.
    let dc = unsafe { GetDC(None) };
    if dc.0.is_null() {
        return None;
    }
    let sampled = crate::glass::estimate_pixels(points.iter().filter_map(|&(x, y)| {
        colorref(unsafe { GetPixel(dc, x, y) }.0)
    }));
    unsafe {
        let _ = ReleaseDC(None, dc);
    }
    sampled
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_desktop_channels_and_ignores_inaccessible_pixels() {
        assert_eq!(colorref(u32::MAX), None);
        assert_eq!(colorref(0x00ff8000), Some([0., 128. / 255., 1.]));
    }

    #[test]
    fn changing_theme_releases_an_idle_worker_and_drops_outdated_samples() {
        let (wake, changes) = mpsc::sync_channel(1);
        let sampler = Sampler {
            selection: Arc::default(),
            wake,
        };
        let (started, sample_start) = mpsc::channel();
        let (complete, next_color) = mpsc::channel();
        let reader = Arc::clone(&sampler.selection);
        let worker = std::thread::spawn(move || {
            observe(reader, changes, Duration::from_secs(60), |points| {
                started.send(points.to_vec()).unwrap();
                next_color.recv().unwrap()
            })
        });
        sampler.set_points(vec![(10, 20)]);
        assert_eq!(
            sample_start.recv_timeout(Duration::from_secs(3)).unwrap(),
            [(10, 20)]
        );
        sampler.set_points(Vec::new());
        sampler.set_points(vec![(30, 40)]);
        complete.send(Some([1., 0., 0.])).unwrap();
        assert_eq!(
            sample_start.recv_timeout(Duration::from_secs(3)).unwrap(),
            [(30, 40)]
        );
        assert!(sampler.color().is_none());
        // An unchanged set of points must not wake the worker for another GDI read.
        sampler.set_points(vec![(30, 40)]);
        let selection = Arc::clone(&sampler.selection);
        drop(sampler);
        complete.send(Some([0., 1., 0.])).unwrap();
        worker.join().unwrap();
        assert_eq!(selection.lock().unwrap().last_color, Some([0., 1., 0.]));
    }
}
