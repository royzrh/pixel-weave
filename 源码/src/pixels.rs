//! 像素重排。颜色匹配只改变排列，绝不把目标图的 RGB 混进结果。
#[cfg(test)]
use image::Rgb;
use image::RgbImage;
use rayon::prelude::*;

pub fn random(state: &mut u32) -> u32 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    *state
}

// 目标编号 -> 打乱后的位置。保存这个置换，就不需要从颜色猜位置。
pub fn permutation(n: usize, seed: u32) -> Vec<u32> {
    let mut p: Vec<_> = (0..n as u32).collect();
    let mut s = seed.max(1);
    for i in (1..n).rev() {
        let j = ((random(&mut s) as u64 * (i + 1) as u64) >> 32) as usize;
        p.swap(i, j);
    }
    p
}
pub fn scatter(img: &RgbImage, map: &[u32]) -> RgbImage {
    let mut out = RgbImage::new(img.width(), img.height());
    for (&i, p) in map.iter().zip(img.pixels()) {
        let k = i as usize * 3;
        out.as_mut()[k..k + 3].copy_from_slice(&p.0);
    }
    out
}
pub fn restore(img: &RgbImage, map: &[u32]) -> RgbImage {
    let mut data = vec![0; map.len() * 3];
    data.par_chunks_mut(3).zip(map).for_each(|(p, &i)| {
        let k = i as usize * 3;
        p.copy_from_slice(&img.as_raw()[k..k + 3]);
    });
    RgbImage::from_raw(img.width(), img.height(), data).unwrap()
}

// 预览采用均匀的 RGB 网格。4096² 时每个通道恰好 8 位。
fn color(i: u32, bits: u32) -> [u8; 3] {
    let r = bits / 3;
    let g = (bits + 2) / 3;
    let b = bits - r - g;
    let level = |x: u32, n: u32| {
        let m = (1 << n) - 1;
        (((x & m) * 255 + m / 2) / m) as u8
    };
    [level(i, r), level(i >> r, g), level(i >> (r + g), b)]
}
#[derive(Clone, Copy, Default)]
struct Dot {
    id: u32,
    rgb: [u8; 3],
}
impl Dot {
    fn y(self) -> usize {
        let [r, g, b] = self.rgb;
        2 * r as usize + 5 * g as usize + b as usize
    }
    fn u(self) -> i16 {
        self.rgb[0] as i16 - self.rgb[1] as i16
    }
    fn v(self) -> i16 {
        self.rgb[2] as i16 - self.rgb[1] as i16
    }
}

// 分块并行计数排序。每个线程先按亮度写到自己的局部数组，最后合并有序块。
// 用可逆的编号混排处理同亮度像素，避免在平坦区域留下扫描线。
fn by_light(n: usize, make: impl Fn(u32) -> [u8; 3] + Sync) -> Vec<Dot> {
    const K: usize = 2041;
    let block = 262144;
    let bins: Vec<_> = (0..n.div_ceil(block))
        .into_par_iter()
        .map(|j| {
            let start = j * block;
            let len = block.min(n - start);
            let mut ends = vec![0usize; K + 1];
            let dots: Vec<_> = (start..start + len)
                .map(|i| {
                    let x = i as u32;
                    let a = (x ^ (x >> 9)).wrapping_mul(0x9e3779b1) & (n as u32 - 1);
                    let id = if n.is_power_of_two() {
                        a ^ (a >> 11)
                    } else {
                        x
                    };
                    let d = Dot { id, rgb: make(id) };
                    ends[d.y() + 1] += 1;
                    d
                })
                .collect();
            for k in 1..=K {
                ends[k] += ends[k - 1]
            }
            let mut pos = ends.clone();
            let mut temp = vec![Dot::default(); len];
            for d in dots {
                let y = d.y();
                temp[pos[y]] = d;
                pos[y] += 1;
            }
            (ends, temp)
        })
        .collect();
    let mut out = Vec::with_capacity(n);
    for y in 0..K {
        for (edges, buf) in &bins {
            out.extend_from_slice(&buf[edges[y]..edges[y + 1]])
        }
    }
    out
}

// 先分亮度层，再将每层按两种色差分别等量切分。
// 对小组做局部交换，只有加权平方误差下降才接受。
// cost(a,y)+cost(b,x)-cost(a,x)-cost(b,y) = 2 (a-b)·(x-y)。
fn arrange(t: &mut [Dot], c: &mut [Dot]) {
    let stripe = if t.len() >= 16384 {
        t.len() / 32
    } else {
        (t.len() / 8).max(1)
    };
    for s in [&mut *t, &mut *c] {
        s.sort_unstable_by_key(|p| p.u());
        for part in s.chunks_mut(stripe) {
            part.sort_unstable_by_key(|p| p.v());
        }
    }
    let mut seed = 1234567;
    for i in 0..t.len() {
        for _ in 0..3 {
            let j = random(&mut seed) as usize % t.len();
            let mut gain = 0;
            for k in 0..3 {
                let dt = t[i].rgb[k] as i32 - t[j].rgb[k] as i32;
                let dc = c[i].rgb[k] as i32 - c[j].rgb[k] as i32;
                gain += dt * dc;
            }
            if gain < 0 {
                c.swap(i, j);
            }
        }
    }
}
pub fn palette(img: &RgbImage) -> RgbImage {
    let n = img.as_raw().len() / 3;
    assert!(n.is_power_of_two() && (64..=1 << 24).contains(&n));
    let bits = n.trailing_zeros();
    let mut t = by_light(n, |i| {
        let k = 3 * i as usize;
        let p = img.as_raw();
        [p[k], p[k + 1], p[k + 2]]
    });
    let mut c = by_light(n, |i| color(i, bits));
    let layer = (n / 64).max(64);
    t.par_chunks_mut(layer)
        .zip(c.par_chunks_mut(layer))
        .for_each(|(a, b)| arrange(a, b));
    let mut out = RgbImage::new(img.width(), img.height());
    for (d, p) in t.iter().zip(c.iter()) {
        let k = d.id as usize * 3;
        out.as_mut()[k..k + 3].copy_from_slice(&p.rgb);
    }
    out
}

// Hilbert 曲线的序号。起点左上，依次进入左下、右下，终点右上。
// 每下降一级，先确定所在象限，再将局部坐标旋转到同一方向。
fn hilbert_rank(mut x: u32, mut y: u32, side: u32) -> u32 {
    let mut d = 0;
    let mut half = side / 2;
    while half != 0 {
        let rx = u32::from(x & half != 0);
        let ry = u32::from(y & half != 0);
        d += half * half * ((3 * rx) ^ ry);
        if ry == 0 {
            if rx == 1 {
                x ^= half - 1;
                y ^= half - 1;
            }
            std::mem::swap(&mut x, &mut y);
        }
        half >>= 1;
    }
    d
}
pub fn hilbert(side: u32) -> RgbImage {
    assert!(matches!(side, 128 | 512 | 1024 | 4096));
    let bits = 2 * side.trailing_zeros();
    let r = bits / 3;
    let g = (bits + 2) / 3;
    let b = bits - r - g;
    let mut out = RgbImage::new(side, side);
    out.as_mut()
        .par_chunks_mut(3 * side as usize)
        .enumerate()
        .for_each(|(y, row)| {
            for (x, p) in row.chunks_exact_mut(3).enumerate() {
                let d = hilbert_rank(x as u32, y as u32, side);
                // 由高到低排列 R、G、B，再换回 color() 的通道编码。
                let index = (d >> (g + b))
                    | (((d >> b) & ((1 << g) - 1)) << r)
                    | ((d & ((1 << b) - 1)) << (r + g));
                p.copy_from_slice(&color(index, bits));
            }
        });
    out
}

// 预览与导出共用同一个起始图。128 档逐色精确对应，大图按采样块的明暗和色差匹配。
pub fn preview_order(start: &RgbImage, end: &RgbImage) -> Vec<u32> {
    let n = 128 * 128;
    assert_eq!(start.dimensions(), (128, 128));
    assert_eq!(end.dimensions(), start.dimensions());
    let pack = |img: &RgbImage| by_light(n, |i| img.get_pixel(i % 128, i / 128).0);
    let mut src = pack(start);
    let mut dst = pack(end);
    for v in [&mut src, &mut dst] {
        v.sort_unstable_by_key(|p| (p.y(), p.rgb));
    }
    for (a, b) in dst.chunks_mut(256).zip(src.chunks_mut(256)) {
        if !a.iter().zip(b.iter()).all(|(x, y)| x.rgb == y.rgb) {
            arrange(a, b)
        }
    }
    let mut order = vec![0; n];
    for (s, t) in src.iter().zip(&dst) {
        order[t.id as usize] = s.id;
    }
    order
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn continuous_path() {
        for side in [128u32, 512, 1024, 4096] {
            // 逐段检查路径相邻、没有漏格，4096 档也检查所有颜色。
            let mut path = vec![u32::MAX; (side * side) as usize];
            for i in 0..side * side {
                let d = hilbert_rank(i % side, i / side, side);
                assert_eq!(path[d as usize], u32::MAX);
                path[d as usize] = i;
            }
            assert_eq!(path[0], 0);
            assert_eq!(path.last(), Some(&(side - 1)));
            assert!(path.windows(2).all(|p| (p[0] % side).abs_diff(p[1] % side)
                + (p[0] / side).abs_diff(p[1] / side)
                == 1));
        }
    }
    #[test]
    fn invert() {
        let img = RgbImage::from_fn(373, 91, |x, y| Rgb([x as u8, y as u8, 88]));
        let p = permutation(373 * 91, 19);
        let shuffled = scatter(&img, &p);
        assert_ne!(img, shuffled);
        assert_eq!(restore(&shuffled, &p), img);
    }
    #[test]
    fn colors() {
        for w in [128u32, 512, 1024] {
            let img = RgbImage::from_fn(w, w, |x, y| Rgb([x as u8, y as u8, 99]));
            let mut got: Vec<_> = palette(&img).pixels().map(|p| p.0).collect();
            let mut expected: Vec<_> = (0..w * w)
                .map(|i| color(i, (w * w).trailing_zeros()))
                .collect();
            got.sort_unstable();
            expected.sort_unstable();
            assert_eq!(got, expected);
            assert!(got.windows(2).all(|s| s[0] != s[1]));
        }
    }
}
