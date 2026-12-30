//! The speakers, through what Windows has always had for it: no library, and
//! it follows the player's choice of device.

use std::ptr::null_mut;
use std::time::{Duration, Instant};

use windows_sys::Win32::Media::Audio::*;
use windows_sys::Win32::Media::{MMTIME, TIME_SAMPLES};

/// Blocks on their way at once: enough not to stutter, few enough that a
/// sound comes when it should.
const BLOCKS: usize = 4;
/// Speakers that take nothing for this long are gone.
const STUCK: Duration = Duration::from_millis(500);
const HEADER: u32 = size_of::<WAVEHDR>() as u32;

/// Open speakers: 16 bits, two channels.
pub struct SoundOut {
    device: HWAVEOUT,
    /// Windows reads both while a block plays, so neither may move.
    blocks: Vec<(Box<WAVEHDR>, Box<[i16]>)>,
    next: usize,
    /// Samples handed over so far, for each ear.
    sent: u32,
}

impl SoundOut {
    /// `block` is how many samples come at once, for each ear.
    pub fn open(rate: u32, block: usize) -> Option<Self> {
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: 2,
            nSamplesPerSec: rate,
            nAvgBytesPerSec: rate * 4,
            nBlockAlign: 4,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let mut device: HWAVEOUT = null_mut();
        // SAFETY: both pointers live until the call returns, and there is no
        // callback.
        let r = unsafe { waveOutOpen(&mut device, WAVE_MAPPER, &format, 0, 0, CALLBACK_NULL) };
        if r != 0 {
            return None;
        }
        let mut out = Self {
            device,
            blocks: Vec::new(),
            next: 0,
            sent: 0,
        };
        for _ in 0..BLOCKS {
            let mut samples = vec![0i16; 2 * block].into_boxed_slice();
            let mut head = Box::new(WAVEHDR {
                lpData: samples.as_mut_ptr().cast(),
                dwBufferLength: size_of_val(&*samples) as u32,
                dwBytesRecorded: 0,
                dwUser: 0,
                dwFlags: 0,
                dwLoops: 0,
                lpNext: null_mut(),
                reserved: 0,
            });
            // SAFETY: the header and what it points to are on the heap and
            // are only let go after `drop` has unprepared them.
            if unsafe { waveOutPrepareHeader(device, &mut *head, HEADER) } != 0 {
                return None;
            }
            // Free to be filled.
            head.dwFlags |= WHDR_DONE;
            out.blocks.push((head, samples));
        }
        Some(out)
    }

    /// Hand over a block, waiting until there is room for it. False if the
    /// speakers are gone.
    pub fn write(&mut self, block: &[i16]) -> bool {
        let (head, samples) = &mut self.blocks[self.next];
        let since = Instant::now();
        // SAFETY: the header is ours; Windows sets the flag from outside.
        while unsafe { std::ptr::read_volatile(&raw const head.dwFlags) } & WHDR_DONE == 0 {
            if since.elapsed() > STUCK {
                return false;
            }
            std::thread::sleep(Duration::from_millis(3));
        }
        samples.copy_from_slice(block);
        head.dwFlags &= !WHDR_DONE;
        self.next = (self.next + 1) % BLOCKS;
        self.sent = self.sent.wrapping_add(block.len() as u32 / 2);
        // SAFETY: prepared in `open`, and done with its last turn.
        unsafe { waveOutWrite(self.device, &mut **head, HEADER) == 0 }
    }
}

impl SoundOut {
    /// Samples handed over that have not been heard yet.
    pub fn ahead(&self) -> u32 {
        // SAFETY: all zeros is a plain time of 0.
        let mut now: MMTIME = unsafe { std::mem::zeroed() };
        now.wType = TIME_SAMPLES;
        let size = size_of::<MMTIME>() as u32;
        // SAFETY: the device is open, and `now` lives until the call returns.
        let r = unsafe { waveOutGetPosition(self.device, &mut now, size) };
        if r != 0 || now.wType != TIME_SAMPLES {
            return 0;
        }
        // SAFETY: it says that it counted samples.
        let heard = unsafe { now.u.sample };
        let ahead = self.sent.wrapping_sub(heard);
        // Never more than there can be on the way: a second would be wrong.
        if ahead < 44_100 { ahead } else { 0 }
    }
}

impl Drop for SoundOut {
    fn drop(&mut self) {
        // SAFETY: a reset gives every block back, so that they can be let go.
        unsafe {
            waveOutReset(self.device);
            for (head, _) in &mut self.blocks {
                waveOutUnprepareHeader(self.device, &mut **head, HEADER);
            }
            waveOutClose(self.device);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Silence, so nobody hears the test. Not every computer has speakers.
    #[test]
    #[ignore = "needs speakers"]
    fn blocks_go_out_as_fast_as_they_are_heard() {
        let mut out = SoundOut::open(44_100, 512).expect("speakers");
        let since = Instant::now();
        for _ in 0..172 {
            assert!(out.write(&[0; 1024]));
        }
        let ahead = out.ahead() as f32 / 44.1;
        println!("{ahead} ms on the way");
        assert!((20.0..150.0).contains(&ahead), "{ahead} ms on the way");
        let took = since.elapsed().as_secs_f32();
        assert!((1.7..2.3).contains(&took), "two seconds took {took}");
        let since = Instant::now();
        drop(out);
        assert!(since.elapsed() < Duration::from_millis(300));
    }
}
