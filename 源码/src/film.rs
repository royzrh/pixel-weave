//! 双图转换：降低工作分辨率，移动同一批种子，渲染到最近种子的 Voronoi 单元。
use crate::pixels::random;
use eframe::egui::{Color32, ColorImage};
use image::RgbImage;
use rayon::prelude::*;
type Pt = [f32; 2];
const STEPS: usize = 120;
pub const EDGE: u32 = 192;
// 以长边 128 格为位移基准，让同一画面比例的移动代价不随粒子密度变化。
const TRAVEL_BASE: f32 = 128.;
const SCALE: usize = 6;
const TRAVEL: f32 = 9.0;

pub struct Film {
    keys: Vec<Vec<Pt>>,
    colors: Vec<[u8; 3]>,
    w: usize,
    h: usize,
}

// 一次交换的能量差除以 2。颜色和位置都是平方距离，可直接用两个差向量的内积计算。
fn assign(src: &RgbImage, target: &RgbImage, travel: f32) -> Vec<usize> {
    let (w, h) = (src.width() as usize, src.height() as usize);
    let n = w * h;
    let lambda = travel.sqrt() * TRAVEL_BASE / w.max(h) as f32;
    let features = |img: &RgbImage| {
        img.pixels()
            .enumerate()
            .map(|(i, p)| {
                [
                    p[0] as f32,
                    p[1] as f32,
                    p[2] as f32,
                    (i % w) as f32 * lambda,
                    (i / w) as f32 * lambda,
                ]
            })
            .collect::<Vec<_>>()
    };
    let a = features(src);
    let b = features(target);
    let mut map: Vec<_> = (0..n).collect();
    let mut rng = 537199;
    // 从原位置开始，先全局寻找有益交换，再缩小搜索范围。每次交换保持一一对应。
    for (radius, passes) in [
        (0, 32), // 半径为 0 表示全图采样。
        (48, 36),
        (24, 36),
        (12, 32),
        (6, 24),
        (3, 20),
        (1, 10),
    ] {
        let r = radius.min(w.max(h) as i32);
        for _ in 0..passes {
            for i in 0..n {
                let j = if radius == 0 {
                    random(&mut rng) as usize % n
                } else {
                    let mut offset = || (random(&mut rng) % (2 * r + 1) as u32) as i32 - r;
                    let x = (i % w) as i32 + offset();
                    let y = (i / w) as i32 + offset();
                    if x < 0 || x >= w as i32 || y < 0 || y >= h as i32 {
                        continue;
                    }
                    y as usize * w + x as usize
                };
                let (s, t) = (map[i], map[j]);
                let mut delta = 0.;
                for k in 0..5 {
                    delta += (a[s][k] - a[t][k]) * (b[i][k] - b[j][k]);
                }
                if delta < -0.001 {
                    map.swap(i, j)
                }
            }
        }
    }
    map
}

impl Film {
    pub fn new(src: &RgbImage, goal: &RgbImage) -> Self {
        Self::build(src, goal, TRAVEL)
    }
    fn build(src: &RgbImage, goal: &RgbImage, weight: f32) -> Self {
        let (w, h) = (src.width() as usize, src.height() as usize);
        let map = assign(src, goal, weight);
        let colors = map
            .iter()
            .map(|&i| src.get_pixel((i % w) as u32, (i / w) as u32).0)
            .collect();
        let center = |i: usize| [(i % w) as f32 + 0.5, (i / w) as f32 + 0.5];
        let mut pts: Vec<_> = map.iter().map(|&id| center(id)).collect();
        let mut rng = 17537;
        let mut noise = || random(&mut rng) as f32 / u32::MAX as f32 - 0.5;
        let anchors: Vec<_> = (0..w * h)
            .map(|i| {
                let [x, y] = center(i);
                let radius = if map[i] == i { 0. } else { 0.38 };
                [x + noise() * radius, y + noise() * radius]
            })
            .collect();
        let mut keys = vec![pts.clone()];
        let mut vel = vec![[0., 0.]; w * h];
        let mut force = vel.clone();
        let stride = w + 2;
        let mut heads = vec![usize::MAX; stride * (h + 2)];
        let mut chain = vec![0; w * h];
        // 固定模拟步长，拖进度条或导出时重用轨迹。短程斥力和目标引力同时作用。
        for tick in 0..STEPS {
            heads.fill(usize::MAX);
            force.fill([0., 0.]);
            let time = tick as f32 / STEPS as f32;
            let pull = (time * 2.5).min(1.) * 0.036;
            for (i, &[x, y]) in pts.iter().enumerate() {
                let id = (y as usize + 1) * stride + x as usize + 1;
                for row in [id - stride, id, id + stride] {
                    for &head in &heads[row - 1..=row + 1] {
                        let mut j = head;
                        while j != usize::MAX {
                            let dx = x - pts[j][0];
                            let dy = y - pts[j][1];
                            let d2 = dx * dx + dy * dy;
                            if d2 < 0.95 * 0.95 {
                                let p = 0.29 * (0.95 / d2.max(0.00001).sqrt() - 1.);
                                force[i][0] += dx * p;
                                force[i][1] += dy * p;
                                force[j][0] -= dx * p;
                                force[j][1] -= dy * p;
                            }
                            j = chain[j]
                        }
                    }
                }
                chain[i] = heads[id];
                heads[id] = i;
                let dx = anchors[i][0] - x;
                let dy = anchors[i][1] - y;
                let k = pull / (1. + 0.20 * (dx * dx + dy * dy).sqrt().sqrt());
                force[i][0] += k * dx;
                force[i][1] += k * dy;
            }
            for i in 0..pts.len() {
                for c in 0..2 {
                    let edge = if c == 0 { w } else { h };
                    let v = vel[i][c] * 0.78 + force[i][c];
                    let x = pts[i][c] + v;
                    pts[i][c] = x.clamp(0.36, edge as f32 - 0.36);
                    vel[i][c] = if x == pts[i][c] { v } else { -0.15 * v }
                }
            }
            let q =
                ((tick as f32 + 1. - 0.72 * STEPS as f32) / (0.28 * STEPS as f32)).clamp(0., 1.);
            let settle = q * q * (3. - 2. * q);
            keys.push(
                pts.iter()
                    .zip(&anchors)
                    .map(|(p, a)| [p[0] + (a[0] - p[0]) * settle, p[1] + (a[1] - p[1]) * settle])
                    .collect(),
            );
        }
        Self { keys, colors, w, h }
    }
    pub fn grid(&self) -> RgbImage {
        RgbImage::from_fn(self.w as u32, self.h as u32, |x, y| {
            image::Rgb(self.colors[y as usize * self.w + x as usize])
        })
    }
    pub fn frame(&self, t: f32) -> RgbImage {
        let mut img = RgbImage::new((self.w * SCALE) as u32, (self.h * SCALE) as u32);
        self.render(t, img.as_mut().as_chunks_mut::<3>().0, |rgb| rgb);
        img
    }
    pub fn preview(&self, t: f32) -> ColorImage {
        let mut img = ColorImage::filled([self.w * SCALE, self.h * SCALE], Color32::TRANSPARENT);
        self.render(t, img.pixels_mut(), |[r, g, b]| Color32::from_rgb(r, g, b));
        img
    }
    fn render<P: Send>(&self, t: f32, pixels: &mut [P], color: impl Fn([u8; 3]) -> P + Sync) {
        let (w, h) = (self.w * SCALE, self.h * SCALE);
        let s = SCALE as f32;
        let u = t.clamp(0., 1.);
        let kf = STEPS as f32 * (0.55 * u + 0.45 * u * u * (3. - 2. * u));
        let k = (kf as usize).min(STEPS - 1);
        let f = kf - k as f32;
        // 每带覆盖三行网格，减少重复入队。直接写入预览纹理或导出用的 RGB 缓冲区。
        let r = (s * 1.45).ceil() as i32;
        const BAND: usize = SCALE * 3;
        let mut bands: Vec<_> = (0..h.div_ceil(BAND))
            .map(|_| Vec::with_capacity(self.w * 7))
            .collect();
        // 较大的空隙通过扩展搜索邻近分块填充，避免逐点扫描全部种子。
        const TILE: usize = SCALE * 4;
        let cols = w.div_ceil(TILE);
        let rows = h.div_ceil(TILE);
        let mut buckets: Vec<_> = (0..cols * rows).map(|_| Vec::with_capacity(20)).collect();
        for (i, (a, b)) in self.keys[k].iter().zip(&self.keys[k + 1]).enumerate() {
            let x = (a[0] + (b[0] - a[0]) * f) * s - 0.5;
            let y = (a[1] + (b[1] - a[1]) * f) * s - 0.5;
            buckets[(y as usize / TILE) * cols + x as usize / TILE].push((x, y, i));
            let lo = (y as i32 - r).max(0) as usize / BAND;
            let hi = (y as i32 + r).min(h as i32 - 1) as usize / BAND;
            for band in &mut bands[lo..=hi] {
                band.push((x, y, i as u32))
            }
        }
        pixels
            .par_chunks_mut(w * BAND)
            .zip(bands)
            .enumerate()
            .for_each(|(row, (out, sites))| {
                let base = row * BAND;
                let mut dist = vec![(r * r) as f32; out.len()];
                let mut ids = vec![u32::MAX; out.len()];
                for (x, y, id) in sites {
                    let left = (x as i32 - r).max(0) as usize;
                    let right = (x as i32 + r + 1).min(w as i32) as usize;
                    let top = (y as i32 - r).max(base as i32) as usize;
                    let bottom = (y as usize + r as usize + 1).min(base + out.len() / w);
                    for yy in top..bottom {
                        let d = (yy as f32 - y).powi(2);
                        if d >= (r * r) as f32 {
                            continue;
                        }
                        let j = (yy - base) * w;
                        let ds = &mut dist[j + left..j + right];
                        let nearest = &mut ids[j + left..j + right];
                        for (offset, (best, owner)) in ds.iter_mut().zip(nearest).enumerate() {
                            let e = d + ((left + offset) as f32 - x).powi(2);
                            let closer = e < *best;
                            *best = if closer { e } else { *best };
                            *owner = if closer { id } else { *owner };
                        }
                    }
                }
                for (i, (p, &id)) in out.iter_mut().zip(&ids).enumerate() {
                    let best = if id != u32::MAX {
                        id as usize
                    } else {
                        let x = (i % w) as f32;
                        let y = (base + i / w) as f32;
                        let mut j = 0;
                        let mut d = f32::MAX;
                        let bx = x as usize / TILE;
                        let by = y as usize / TILE;
                        for reach in 1..=cols.max(rows) {
                            for ty in by.saturating_sub(reach)..=(by + reach).min(rows - 1) {
                                for tx in bx.saturating_sub(reach)..=(bx + reach).min(cols - 1) {
                                    if reach > 1 && tx.abs_diff(bx).max(ty.abs_diff(by)) < reach {
                                        continue;
                                    }
                                    for &(a, b, k) in &buckets[ty * cols + tx] {
                                        let v = (a - x).powi(2) + (b - y).powi(2);
                                        if v < d {
                                            j = k;
                                            d = v;
                                        }
                                    }
                                }
                            }
                            if d <= ((reach * TILE) as f32).powi(2) {
                                break;
                            }
                        }
                        j
                    };
                    *p = color(self.colors[best])
                }
            });
    }
}

#[test]
fn preview_matches_export() {
    let src = crate::engine::test_image();
    for (w, h) in [(1, 1), (1, 33), (67, 41), (192, 192)] {
        let img = crate::scale::resize(&src, w, h);
        let film = Film::new(&img, &image::imageops::flip_horizontal(&img));
        for t in [0., 0.24, 0.5, 0.99, 1.] {
            let rgb = film.frame(t);
            let preview = film.preview(t);
            assert_eq!(
                preview.resolution(),
                [rgb.width() as usize, rgb.height() as usize]
            );
            assert!(preview.pixels().iter().zip(rgb.pixels()).all(|(p, rgb)| {
                let [r, g, b] = rgb.0;
                *p == Color32::from_rgb(r, g, b)
            }));
        }
    }
}
