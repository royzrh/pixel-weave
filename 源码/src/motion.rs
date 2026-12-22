//! 预计算粒子轨迹。窗口与导出共用同一时间坐标，拖到任意位置都会得到同一帧。
use crate::tr;
use crate::{engine::Mode, pixels, scale};
use image::RgbImage;
use rayon::prelude::*;
use std::{
    io::Write,
    os::windows::process::CommandExt,
    path::Path,
    process::{Command, Stdio},
};

const KEYS: usize = 64;
type Point = [f32; 2];
pub enum Motion {
    Film(crate::film::Film),
    Classic(Classic),
}
pub struct Classic {
    paths: Vec<Vec<Point>>,
    colors: Vec<[f32; 3]>,
    start: RgbImage,
    end: RgbImage,
    step: usize,
}
fn ease(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

// 沿一个轴估计局部累积分布。拥挤区域舒展，稀疏区域收缩，避免直线插值把粒子挤到中心。
fn distribute(pts: &mut [Point], dims: [usize; 2], axis: usize, strength: f32) {
    let n = dims[axis];
    let m = dims[1 - axis];
    if n <= 1 {
        return;
    }
    let stripes = 12.min(m);
    let size = n + 1;
    let mut counts = vec![0.; size * stripes];
    let coord = |p: &Point| {
        let y = (p[1 - axis] * stripes as f32 / m as f32 - 0.5).clamp(0., (stripes - 1) as f32);
        let lo = y as usize;
        (
            p[axis].min(n as f32 - 0.0001),
            lo * size,
            (lo + 1).min(stripes - 1) * size,
            y - lo as f32,
        )
    };
    for p in pts.iter() {
        let (x, a, b, t) = coord(p);
        counts[a + x as usize + 1] += 1. - t;
        counts[b + x as usize + 1] += t;
    }
    for row in counts.chunks_mut(size) {
        for i in 1..size {
            row[i] += row[i - 1]
        }
        let k = n as f32 / row[n].max(1.);
        for x in row {
            *x *= k
        }
    }
    for p in pts {
        let (x, a, b, t) = coord(p);
        let j = x as usize;
        let u = x - j as f32;
        let interp = |idx: usize| counts[idx + j] * (1. - u) + counts[idx + j + 1] * u;
        let new = interp(a) * (1. - t) + interp(b) * t;
        p[axis] = (x + (new - x) * strength).clamp(0.5, n as f32 - 0.5)
    }
}
// 同一网格及相邻网格的近距离排斥。
fn repel(pts: &mut [Point], w: usize, h: usize, strength: f32) {
    let stride = w + 2;
    let mut heads = vec![usize::MAX; (h + 2) * stride];
    let mut next = vec![0; pts.len()];
    let mut forces = vec![[0., 0.]; pts.len()];
    for (i, &[x, y]) in pts.iter().enumerate() {
        let k = (y as usize + 1) * stride + x as usize + 1;
        for r in [k - stride, k, k + stride] {
            for &head in &heads[r - 1..=r + 1] {
                let mut j = head;
                while j != usize::MAX {
                    let dx = x - pts[j][0];
                    let dy = y - pts[j][1];
                    let d2 = dx * dx + dy * dy;
                    if d2 < 1.0 {
                        let push = strength * (1. / d2.max(0.00001).sqrt() - 1.);
                        forces[i][0] += push * dx;
                        forces[i][1] += push * dy;
                        forces[j][0] -= push * dx;
                        forces[j][1] -= push * dy;
                    }
                    j = next[j];
                }
            }
        }
        next[i] = heads[k];
        heads[k] = i;
    }
    for (p, f) in pts.iter_mut().zip(forces) {
        p[0] = (p[0] + f[0]).clamp(0.5, w as f32 - 0.5);
        p[1] = (p[1] + f[1]).clamp(0.5, h as f32 - 0.5);
    }
}
impl Classic {
    pub fn new(img: &RgbImage, source: &RgbImage, mode: Mode, seed: u32) -> Self {
        let palette = mode == Mode::Palette;
        let grid = crate::engine::fit(img, if palette { 128 } else { 160 });
        let (w, h) = (grid.width() as usize, grid.height() as usize);
        let step = (640 / w.max(h)).clamp(4, 8);
        let (rw, rh) = ((w * step) as u32, (h * step) as u32);
        let end = scale::resize(img, rw, rh);
        let start = if palette && source.width() <= rw {
            image::imageops::resize(source, rw, rh, image::imageops::FilterType::Nearest)
        } else {
            scale::resize(source, rw, rh)
        };
        let (order, colors) = if palette {
            let initial = scale::resize(source, 128, 128);
            let map = pixels::preview_order(&initial, &grid);
            let colors = map
                .iter()
                .map(|&id| initial.get_pixel(id % 128, id / 128).0.map(f32::from))
                .collect();
            (map, colors)
        } else {
            (
                pixels::permutation(w * h, seed),
                grid.pixels().map(|p| p.0.map(f32::from)).collect(),
            )
        };
        let point = |k: usize| [(k % w) as f32 + 0.5, (k / w) as f32 + 0.5];
        let pairs: Vec<_> = order
            .iter()
            .enumerate()
            .map(|(i, &j)| {
                let [a, b] = point(j as usize);
                let [x, y] = point(i);
                let wave = ((a + y) * 0.053).sin() * 0.065 + ((b - x) * 0.069).cos() * 0.05;
                ([a, b], [x - a, y - b], wave)
            })
            .collect();
        let paths = (0..=KEYS)
            .into_par_iter()
            .map(|k| {
                let t = k as f32 / KEYS as f32;
                let peak = 4. * t * (1. - t);
                let mut pts: Vec<_> = pairs
                    .iter()
                    .map(|&([a, b], [dx, dy], wave)| {
                        let u = t + wave * peak;
                        let bend = 0.37 * u * (1. - u);
                        let x = (a + dx * u - bend * dy).clamp(0.5, w as f32 - 0.5);
                        let y = (b + dy * u + bend * dx).clamp(0.5, h as f32 - 0.5);
                        [x, y]
                    })
                    .collect();
                if k > 0 && k < KEYS {
                    distribute(&mut pts, [w, h], 0, 0.95);
                    distribute(&mut pts, [w, h], 1, 0.95);
                    distribute(&mut pts, [w, h], 0, 0.7);
                    repel(&mut pts, w, h, 0.36);
                    repel(&mut pts, w, h, 0.32);
                }
                pts
            })
            .collect();
        Self {
            paths,
            colors,
            start,
            end,
            step,
        }
    }

    pub fn frame(&self, t: f32) -> RgbImage {
        if t <= 0. {
            return self.start.clone();
        }
        if t >= 1. {
            return self.end.clone();
        }
        let u = ease(t) * KEYS as f32;
        let k = (u as usize).min(KEYS - 1);
        let f = u - k as f32;
        let (w, h) = (self.end.width() as usize, self.end.height() as usize);
        let s = self.step as f32;
        let r = (s * 1.4).ceil() as i32;
        let inv = 1. / (s * s * 1.96);
        let mut buf = vec![[0f32; 4]; w * h];
        // 按水平带分配绘制工作。每个像素只属于一个线程，带内的粒子顺序保持一致。
        const ROWS: usize = 32;
        let mut bands =
            vec![Vec::with_capacity(self.colors.len() * 2 / h.div_ceil(ROWS)); h.div_ceil(ROWS)];
        for ((a, b), &rgb) in self.paths[k]
            .iter()
            .zip(&self.paths[k + 1])
            .zip(&self.colors)
        {
            let x = (a[0] + f * (b[0] - a[0])) * s - 0.5;
            let y = (a[1] + f * (b[1] - a[1])) * s - 0.5;
            let lo = (y as i32 - r).max(0) as usize / ROWS;
            let hi = (y as i32 + r).min(h as i32 - 1) as usize / ROWS;
            for band in &mut bands[lo..=hi] {
                band.push((x, y, rgb))
            }
        }
        buf.par_chunks_mut(w * ROWS)
            .zip(bands)
            .enumerate()
            .for_each(|(i, (rows, points))| {
                let base = i * ROWS;
                let limit = base + rows.len() / w;
                for (x, y, rgb) in points {
                    let l = (x as i32 - r).max(0) as usize;
                    let right = (x as i32 + r + 1).min(w as i32) as usize;
                    for yy in (y as i32 - r).max(base as i32)..=(y as i32 + r).min(limit as i32 - 1)
                    {
                        let q = 1. - (yy as f32 - y).powi(2) * inv;
                        let off = (yy as usize - base) * w;
                        for (xx, d) in rows[off + l..off + right].iter_mut().enumerate() {
                            let v = (q - ((xx + l) as f32 - x).powi(2) * inv).max(0.);
                            let wt = (v * v * v).powi(2);
                            for c in 0..3 {
                                d[c] += rgb[c] * wt
                            }
                            d[3] += wt;
                        }
                    }
                }
            });
        // 少量密度极低的区域用上下左右有效邻点补足。
        for i in 0..buf.len() {
            if buf[i][3] < 1.0e-12_f32 {
                if i >= w && buf[i - w][3] > 0. {
                    buf[i] = buf[i - w]
                } else if i % w != 0 {
                    buf[i] = buf[i - 1]
                }
            }
        }
        for i in (0..buf.len()).rev() {
            if buf[i][3] < 1.0e-12_f32 {
                if i + w < buf.len() && buf[i + w][3] > 0. {
                    buf[i] = buf[i + w]
                } else if i % w + 1 < w {
                    buf[i] = buf[i + 1]
                }
            }
        }
        let detail = 1. - ease(t.min(1. - t) / 0.13);
        let full = if t < 0.5 { &self.start } else { &self.end };
        let mut out = RgbImage::new(w as u32, h as u32);
        out.as_mut()
            .par_chunks_mut(3)
            .zip(buf.par_iter())
            .zip(full.as_raw().par_chunks(3))
            .for_each(|((p, d), fine)| {
                let weight = (1. - detail) / d[3].max(1.0e-15);
                for c in 0..3 {
                    p[c] = (d[c] * weight + detail * fine[c] as f32 + 0.5) as u8;
                }
            });
        out
    }
}
impl Motion {
    pub fn frame(&self, t: f32) -> RgbImage {
        match self {
            Self::Film(f) => f.frame(t),
            Self::Classic(m) => m.frame(t),
        }
    }
    pub fn export(&self, path: &Path, seconds: u32, fps: u32) -> Result<(), String> {
        let first = self.frame(0.);
        let (w, h) = first.dimensions();
        let size = format!("{w}x{h}");
        let mut child = Command::new("ffmpeg.exe")
            .creation_flags(0x08000000)
            .args([
                "-v",
                "error",
                "-y",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgb24",
                "-s",
                &size,
                "-r",
                &fps.to_string(),
                "-i",
                "pipe:0",
                "-vf",
                "pad=ceil(iw/2)*2:ceil(ih/2)*2",
                "-c:v",
                "libx264",
                "-preset",
                "veryfast",
                "-crf",
                "17",
                "-pix_fmt",
                "yuv420p",
                "-movflags",
                "+faststart",
            ])
            .arg(path)
            .stdin(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| {
                tr(
                    "未找到 FFmpeg，无法导出动画",
                    "Could not start FFmpeg. Check that ffmpeg.exe is on PATH.",
                )
            })?;
        let mut stream = child.stdin.take().unwrap();
        let mut complete = true;
        // 片头、片尾复用静帧，运动段按输出帧率逐帧采样轨迹。
        let lead = fps * 2 / 5;
        let moving = fps * seconds;
        let last = self.frame(1.);
        for i in 0..moving + fps {
            let frame;
            let image = if i <= lead {
                &first
            } else if i >= lead + moving {
                &last
            } else {
                frame = self.frame((i - lead) as f32 / moving as f32);
                &frame
            };
            if stream.write_all(image.as_raw()).is_err() {
                complete = false;
                break;
            }
        }
        drop(stream);
        if child.wait().is_ok_and(|s| s.success()) && complete {
            Ok(())
        } else {
            Err(tr(
                "视频编码失败，请检查保存位置和 FFmpeg",
                "Encoding failed. Check the output folder and FFmpeg installation.",
            )
            .into())
        }
    }
}
