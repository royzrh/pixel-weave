//! One thread owns the platform encoder and the reusable NV12 frame.
use image::RgbImage;
use rayon::prelude::*;
#[cfg(target_os = "windows")]
use std::os::windows::ffi::OsStrExt;
#[cfg(target_os = "macos")]
use std::{ffi::CString, os::unix::ffi::OsStrExt};
use std::{ffi::c_void, path::Path, ptr};

#[cfg(target_os = "windows")]
type PathChar = u16;
#[cfg(target_os = "macos")]
type PathChar = std::ffi::c_char;

unsafe extern "C" {
    fn pw_open(
        out: *mut *mut c_void,
        path: *const PathChar,
        w: u32,
        h: u32,
        fps: u32,
        bitrate: u32,
    ) -> i32;
    fn pw_write(e: *mut c_void, data: *const u8, len: u32, time: i64, duration: i64) -> i32;
    fn pw_close(e: *mut c_void, finish: i32) -> i32;
}

fn check(hr: i32) -> Result<(), i32> {
    if hr < 0 { Err(hr) } else { Ok(()) }
}

pub struct Encoder {
    handle: *mut c_void,
    pixels: Vec<u8>,
    size: (u32, u32),
    fps: u32,
}

impl Encoder {
    pub fn open(path: &Path, size: (u32, u32), fps: u32) -> Result<Self, i32> {
        let (w, h) = (size.0.next_multiple_of(2), size.1.next_multiple_of(2));
        #[cfg(target_os = "windows")]
        let path: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
        #[cfg(target_os = "macos")]
        let path = CString::new(path.as_os_str().as_bytes()).map_err(|_| -1)?;
        let mut handle = ptr::null_mut();
        let pixels = vec![0; (w * h * 3 / 2) as usize];
        // Small frames may contain independently moving pixels right up to
        // the Nyquist limit. Give those frames a higher per-pixel budget.
        let rate = w * h * fps;
        let bitrate = if w.max(h) <= 640 { rate } else { rate / 3 };
        let bitrate = bitrate.clamp(2_000_000, 60_000_000);
        // SAFETY: pw_open copies the terminated path and only publishes an owned
        // handle on success. The raw pointer keeps this type !Send and !Sync.
        check(unsafe { pw_open(&mut handle, path.as_ptr(), w, h, fps, bitrate) })?;
        Ok(Self {
            handle,
            pixels,
            size,
            fps,
        })
    }

    pub fn write(&mut self, index: u32, frame: Option<&RgbImage>) -> Result<(), i32> {
        // Static holds can reuse the last conversion. The sink owns a separate copy.
        if let Some(frame) = frame {
            assert_eq!(frame.dimensions(), self.size);
            nv12(frame, &mut self.pixels);
        }
        // Compute absolute 100 ns boundaries to keep fractional frame times exact.
        let tick = |i: u32| (i as i64 * 10_000_000) / self.fps as i64;
        let time = tick(index);
        // SAFETY: the live encoder copies the frame before returning.
        check(unsafe {
            pw_write(
                self.handle,
                self.pixels.as_ptr(),
                self.pixels.len() as u32,
                time,
                tick(index + 1) - time,
            )
        })
    }

    pub fn finish(mut self) -> Result<(), i32> {
        // SAFETY: take the only handle so Drop cannot release it twice.
        check(unsafe { pw_close(std::mem::replace(&mut self.handle, ptr::null_mut()), 1) })
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            // SAFETY: abort an unfinished export on the same worker.
            unsafe {
                pw_close(self.handle, 0);
            }
        }
    }
}

// BT.601 limited-range Y with one interleaved chroma pair per 2x2 block.
// Match the FFmpeg path's black padding at odd right and bottom edges.
fn nv12(frame: &RgbImage, dst: &mut [u8]) {
    let (w, h) = (frame.width() as usize, frame.height() as usize);
    let stride = w.next_multiple_of(2);
    let (luma, chroma) = dst.split_at_mut(stride * h.next_multiple_of(2));
    let rgb = frame.as_raw();
    luma.par_chunks_exact_mut(stride * 2)
        .zip(chroma.par_chunks_exact_mut(stride))
        .enumerate()
        .for_each(|(y, (yy, uv))| {
            for x in (0..stride).step_by(2) {
                let (mut rs, mut gs, mut bs) = (0, 0, 0);
                for j in 0..2 {
                    for i in 0..2 {
                        let k = (w * (2 * y + j) + x + i) * 3;
                        let value = if x + i < w && 2 * y + j < h {
                            let r = rgb[k] as i32;
                            let g = rgb[k + 1] as i32;
                            let b = rgb[k + 2] as i32;
                            rs += r;
                            gs += g;
                            bs += b;
                            16 + ((66 * r + 129 * g + 25 * b + 128) >> 8)
                        } else {
                            16
                        };
                        yy[j * stride + x + i] = value as u8;
                    }
                }
                uv[x] = (128 + ((-38 * rs - 74 * gs + 112 * bs + 512) >> 10)) as u8;
                uv[x + 1] = (128 + ((112 * rs - 94 * gs - 18 * bs + 512) >> 10)) as u8;
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "macos")]
    #[test]
    fn avfoundation_writes_odd_frames_at_both_rates() {
        for fps in [60, 120] {
            let path =
                std::env::temp_dir().join(format!("weave-native-{}-{fps}.mp4", std::process::id()));
            std::fs::File::create_new(&path).unwrap();
            let frame = RgbImage::from_pixel(127, 125, image::Rgb([255, 0, 0]));
            let mut encoder = Encoder::open(&path, frame.dimensions(), fps).unwrap();
            for i in 0..fps {
                encoder.write(i, (i == 0).then_some(&frame)).unwrap();
            }
            encoder.finish().unwrap();
            let result = std::fs::read(&path).unwrap();
            std::fs::remove_file(path).unwrap();
            assert_eq!(&result[4..8], b"ftyp");
            assert!(result.windows(4).any(|tag| tag == b"moov"));
        }
    }

    #[test]
    fn nv12_black_padding_and_chroma() {
        let mut out = [0; 6];
        nv12(&RgbImage::from_pixel(1, 1, image::Rgb([255; 3])), &mut out);
        assert_eq!(out, [235, 16, 16, 16, 128, 128]);
        nv12(
            &RgbImage::from_pixel(2, 2, image::Rgb([255, 0, 0])),
            &mut out,
        );
        assert_eq!(out, [82, 82, 82, 82, 90, 240]);
    }
}
