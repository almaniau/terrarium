//! F3 debug overlay and a heap-counting allocator.

use std::alloc::{GlobalAlloc, Layout, System};
use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use macroquad::prelude::*;
use terrarium_core::SimState;

use crate::camera::Camera;
use crate::font::{Font, LINE};
use crate::pacing::WindowState;
use crate::render::chunks::ChunkStats;
use crate::ui::Layout as UiLayout;

static HEAP_BYTES: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    /// Allocations made on this thread. Const and without a destructor, so
    /// the allocator may touch it.
    static MADE_HERE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn count_here() {
    let _ = MADE_HERE.try_with(|n| n.set(n.get() + 1));
}

/// How many allocations this thread has made, for tests that a frame makes none.
#[cfg(test)]
pub fn allocations_here() -> usize {
    MADE_HERE.try_with(|n| n.get()).unwrap_or(0)
}

/// Wraps the system allocator to report live heap bytes. Process RSS on a GPU
/// app is dominated by the graphics driver, so this is the number we own.
pub struct CountingAlloc;

// SAFETY: forwards every call to `System` unchanged; only adds bookkeeping.
unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            HEAP_BYTES.fetch_add(l.size(), Relaxed);
            count_here();
        }
        p
    }

    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc_zeroed(l) };
        if !p.is_null() {
            HEAP_BYTES.fetch_add(l.size(), Relaxed);
            count_here();
        }
        p
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) };
        HEAP_BYTES.fetch_sub(l.size(), Relaxed);
    }

    unsafe fn realloc(&self, p: *mut u8, l: Layout, new_size: usize) -> *mut u8 {
        let q = unsafe { System.realloc(p, l, new_size) };
        if !q.is_null() {
            count_here();
            HEAP_BYTES.fetch_add(new_size, Relaxed);
            HEAP_BYTES.fetch_sub(l.size(), Relaxed);
        }
        q
    }
}

pub fn heap_bytes() -> usize {
    HEAP_BYTES.load(Relaxed)
}

pub fn process_rss_bytes() -> Option<usize> {
    memory_stats::memory_stats().map(|m| m.physical_mem)
}

/// Fixed-size ring buffer of samples; no allocation after construction.
struct Ring<const N: usize> {
    buf: [f32; N],
    len: usize,
    pos: usize,
}

impl<const N: usize> Ring<N> {
    fn new() -> Self {
        Self {
            buf: [0.0; N],
            len: 0,
            pos: 0,
        }
    }

    fn push(&mut self, v: f32) {
        self.buf[self.pos] = v;
        self.pos = (self.pos + 1) % N;
        self.len = (self.len + 1).min(N);
    }

    fn avg(&self) -> f32 {
        if self.len == 0 {
            return 0.0;
        }
        self.buf[..self.len].iter().sum::<f32>() / self.len as f32
    }

    fn max(&self) -> f32 {
        self.buf[..self.len].iter().copied().fold(0.0, f32::max)
    }
}

pub struct DebugOverlay {
    pub visible: bool,
    frame_ms: Ring<120>,
    tick_ms: Ring<100>,
    rss_mb: f32,
    last_mem_sample: f64,
    startup_ms: f32,
    text: String,
}

impl DebugOverlay {
    pub fn new(startup_ms: f32) -> Self {
        Self {
            visible: false,
            frame_ms: Ring::new(),
            tick_ms: Ring::new(),
            rss_mb: 0.0,
            last_mem_sample: f64::NEG_INFINITY,
            startup_ms,
            text: String::with_capacity(512),
        }
    }

    pub fn set_startup_ms(&mut self, ms: f32) {
        self.startup_ms = ms;
    }

    pub fn record_frame(&mut self, ms: f32) {
        self.frame_ms.push(ms);
    }

    pub fn record_tick(&mut self, ms: f32) {
        self.tick_ms.push(ms);
    }

    pub fn draw(
        &mut self,
        font: &Font,
        layout: &UiLayout,
        sim: &SimState,
        chunks: ChunkStats,
        window: WindowState,
        cam: &Camera,
    ) {
        if !self.visible {
            return;
        }
        let now = get_time();
        if now - self.last_mem_sample > 0.5 {
            self.last_mem_sample = now;
            self.rss_mb = process_rss_bytes().unwrap_or(0) as f32 / 1_048_576.0;
        }
        let heap_mb = heap_bytes() as f32 / 1_048_576.0;

        self.text.clear();
        let _ = write!(
            self.text,
            "FPS {}  frame {:.2} ms (max {:.2})\n\
             tick {:.3} ms (max {:.3})  #{}\n\
             chunks drawn {}  resident {}  baked {}\n\
             mem process {:.1} MB  heap {:.1} MB\n\
             camera ({:.1}, {:.1}) x{:.1}  {:?}\n\
             villagers {}  path queue {}  {}\n\
             seed {}  startup {:.0} ms",
            get_fps(),
            self.frame_ms.avg(),
            self.frame_ms.max(),
            self.tick_ms.avg(),
            self.tick_ms.max(),
            sim.tick,
            chunks.drawn,
            chunks.resident,
            chunks.baked_this_frame,
            self.rss_mb,
            heap_mb,
            cam.center.x,
            cam.center.y,
            cam.scale,
            window,
            sim.villagers.len(),
            sim.path_queue_len(),
            sim.path_stats().map_or(String::new(), |p| format!(
                "searches {} cached {} failed {}",
                p.searches, p.cache_hits, p.failures
            )),
            sim.seed,
            self.startup_ms,
        );

        let (s, top) = (layout.s, layout.bar.h);
        let lines = self.text.lines().count() as f32;
        let pad = 3.0 * s;
        let (w, h) = (Font::width(&self.text, s), lines * LINE * s);
        let x = screen_width() - w - 3.0 * pad;
        draw_rectangle(
            x - pad,
            top + pad,
            w + 2.0 * pad,
            h + 2.0 * pad,
            Color::new(0.0, 0.0, 0.0, 0.6),
        );
        font.draw(&self.text, x, top + 2.0 * pad, s, WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_average_and_max() {
        let mut r: Ring<3> = Ring::new();
        assert_eq!(r.avg(), 0.0);
        for v in [1.0, 2.0, 3.0, 10.0] {
            r.push(v);
        }
        // Oldest (1.0) evicted.
        assert_eq!(r.avg(), 5.0);
        assert_eq!(r.max(), 10.0);
    }
}
