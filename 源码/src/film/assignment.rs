//! 双图配对。每个目标位置只保存一个来源索引，校正值仅用于比较交换代价。
use crate::pixels::random;
use image::RgbImage;

type Feature = [f32; 6];

fn features(img: &RgbImage) -> Vec<Feature> {
    let (w, h) = img.dimensions();
    // 跨越整个长边的代价相当于约 8 级亮度差，只在颜色接近时偏好短路径。
    let step = 8.0 / w.max(h) as f32;
    img.enumerate_pixels()
        .map(|(x, y, p)| {
            let [r, g, b] = p.0.map(f32::from);
            let l = 0.299 * r + 0.587 * g + 0.114 * b;
            let rg = 0.62 * (r - g);
            let gb = 0.62 * 1.35 * (g - b);
            [l, rg, gb, x as f32 * step, y as f32 * step, 0.]
        })
        .collect()
}

struct Profile {
    mean: f32,
    deviation: f32,
    hues: [f32; 16],
}

impl Profile {
    fn measure(colors: &[Feature]) -> Self {
        let n = colors.len() as f64;
        let mean = colors.iter().map(|p| f64::from(p[0])).sum::<f64>() / n;
        let variance = colors
            .iter()
            .map(|p| (f64::from(p[0]) - mean).powi(2))
            .sum::<f64>()
            / n;
        // 用两条色差轴上的方向描述色相。按彩度加权，在相邻扇区间插值。
        let mut hues = [0.; 16];
        for p in colors {
            let h = p[2].atan2(p[1]) * 8. / std::f32::consts::PI + 8.;
            let chroma = (p[1] * p[1] + p[2] * p[2]).sqrt();
            hues[h as usize % 16] += chroma * (1. - h.fract());
            hues[(h as usize + 1) % 16] += chroma * h.fract();
        }
        let norm = hues.iter().map(|x| x * x).sum::<f32>().sqrt().max(1.);
        Self {
            mean: mean as f32,
            deviation: variance.sqrt() as f32,
            hues: hues.map(|x| x / norm),
        }
    }
}

// 共同色相较少或反差相差很大时，优先还原相对明暗。变换只作用于
// 匹配特征，渲染仍从来源图取原色。灰度图的色相向量为零。
fn adapt(source: &mut [Feature], target: &mut [Feature]) -> f32 {
    let src = Profile::measure(source);
    let dst = Profile::measure(target);
    let overlap = src
        .hues
        .iter()
        .zip(dst.hues)
        .map(|(x, y)| x * y)
        .sum::<f32>();
    let contrast_ratio =
        src.deviation.min(dst.deviation) / src.deviation.max(dst.deviation).max(1.);
    let chroma_weight =
        0.2 + 0.8 * (overlap * 1.5).min(1.).powi(2) * (1.25 * contrast_ratio).min(1.);
    for (colors, profile) in [(source, src), (target, dst)] {
        let scale = (50. / profile.deviation.max(1.)).clamp(0.5, 5.);
        for p in colors {
            p[0] = (p[0] - profile.mean) * scale;
            p[1] *= chroma_weight;
            p[2] *= chroma_weight;
            p[5] = -0.5 * (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]);
        }
    }
    chroma_weight
}

struct Grid {
    w: usize,
    h: usize,
}

impl Grid {
    fn neighbors(&self, i: usize, radius: usize) -> impl Iterator<Item = usize> {
        let (x, y) = (i % self.w, i / self.w);
        let xs = x.saturating_sub(radius)..=(x + radius).min(self.w - 1);
        (y.saturating_sub(radius)..=(y + radius).min(self.h - 1))
            .flat_map(move |row| xs.clone().map(move |col| row * self.w + col))
    }

    // 局部反差大的地方优先匹配。色量不足时，让平坦区域多承担一些色差。
    fn contrast(&self, goal: &[Feature], chroma_weight: f32) -> Vec<f32> {
        let radius = (self.w.max(self.h) / 18).max(1);
        let light: Vec<_> = goal.iter().map(|p| p[0] + 0.2 * p[1]).collect();
        (0..goal.len())
            .map(|i| {
                let (mut sum, mut sq, mut n) = (0., 0., 0.);
                for j in self.neighbors(i, radius) {
                    let l = light[j];
                    sum += l;
                    sq += l * l;
                    n += 1.;
                }
                let sigma = (sq / n - (sum / n).powi(2)).max(0.).sqrt();
                1. + chroma_weight * 1.2 * sigma / (sigma + 25.)
            })
            .collect()
    }

    fn sample(&self, i: usize, radius: i32, rng: &mut u32) -> Option<usize> {
        if radius == 0 {
            return Some(random(rng) as usize % (self.w * self.h));
        }
        let mut offset = || (random(rng) % (2 * radius + 1) as u32) as i32 - radius;
        let x = (i % self.w) as i32 + offset();
        let y = (i / self.w) as i32 + offset();
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            return None;
        }
        Some(y as usize * self.w + x as usize)
    }
}

// 代价为「目标权重 × 色差平方 + 位移平方」。第六维处理不同目标权重下
// 无法互相抵消的来源颜色模长。返回交换后的代价增量的一半。
fn delta(a: Feature, b: Feature, i: Feature, j: Feature) -> f32 {
    let mut d = (a[5] - b[5]) * (i[5] - j[5]);
    for c in 0..5 {
        d += (a[c] - b[c]) * (i[c] - j[c]);
    }
    d
}

pub(super) fn assign(src: &RgbImage, target: &RgbImage) -> Vec<usize> {
    assert_eq!(src.dimensions(), target.dimensions());
    let grid = Grid {
        w: src.width() as usize,
        h: src.height() as usize,
    };
    let n = grid.w * grid.h;
    let mut map: Vec<_> = (0..n).collect();
    if src == target {
        return map;
    }
    let mut a = features(src);
    let mut goal = features(target);
    let chroma_weight = adapt(&mut a, &mut goal);
    let weights = grid.contrast(&goal, chroma_weight);
    let mut b = goal.clone();
    let mut rng = 537199;

    // 先全图配对，然后逐步缩小色差统计范围。让邻近像素分担相似的偏色，
    // 保持它们在目标里的相对明暗和色彩变化，避免把局部细节抹成同一色块。
    for (pass, radius) in [0, 4, 3, 2, 1, 1, 1].into_iter().enumerate() {
        let gain = if pass >= 5 {
            [0.8 + 0.17 * chroma_weight, 0.97, 0.97]
        } else {
            [0.55 + 0.38 * chroma_weight, 0.85, 0.85]
        };
        for i in 0..n {
            let mut bias = [0.; 3];
            let mut count = 0f32;
            if radius > 0 {
                for j in grid.neighbors(i, radius) {
                    for c in 0..3 {
                        bias[c] += a[map[j]][c] - goal[j][c];
                    }
                    count += 1.;
                }
            }
            for c in 0..3 {
                b[i][c] = (goal[i][c] + bias[c] / count.max(1.) * gain[c]) * weights[i];
            }
            b[i][5] = weights[i];
        }
        let search = if pass == 0 {
            [(0, 85), (24, 15), (5, 9)]
        } else {
            [(0, 16), (10, 9), (2, 9)]
        };
        for (reach, passes) in search {
            for _ in 0..passes {
                for i in 0..n {
                    let Some(j) = grid.sample(i, reach, &mut rng) else {
                        continue;
                    };
                    if delta(a[map[i]], a[map[j]], b[i], b[j]) < -0.001 {
                        map.swap(i, j);
                    }
                }
            }
        }
        // 给仍然突兀的色点更多跨区域交换机会。
        if pass >= 4 {
            for i in 0..n {
                let s = a[map[i]];
                let error = (0..3)
                    .map(|c| (s[c] - b[i][c] / weights[i]).powi(2))
                    .sum::<f32>();
                if error < 30. * 30. {
                    continue;
                }
                let (mut best, mut index) = (0., i);
                for _ in 0..256 {
                    let j = random(&mut rng) as usize % n;
                    let d = delta(s, a[map[j]], b[i], b[j]);
                    if d < best {
                        best = d;
                        index = j;
                    }
                }
                map.swap(i, index);
            }
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    #[test]
    fn moves_distant_blocks_even_when_contrast_is_low() {
        let src = RgbImage::from_fn(96, 32, |x, _| Rgb([if x < 48 { 109 } else { 128 }; 3]));
        let target = image::imageops::flip_horizontal(&src);
        let map = assign(&src, &target);
        let correct = map
            .iter()
            .enumerate()
            .filter(|&(i, &s)| (s % 96 < 48) != (i % 96 < 48))
            .count();
        assert!(correct * 100 >= map.len() * 98);
        assert_eq!(map, assign(&src, &target));
        let mut ids = map;
        ids.sort_unstable();
        assert!(ids.into_iter().eq(0..96 * 32));
    }

    #[test]
    fn preserves_shading_when_the_palettes_disagree() {
        let src = RgbImage::from_fn(80, 60, |x, _| Rgb([10, (x * 2) as u8, 140]));
        let target = RgbImage::from_fn(80, 60, |x, y| {
            let light = if (x / 10 + y / 10) % 2 == 0 { 128 } else { 20 };
            Rgb([220, light, 0])
        });
        let map = assign(&src, &target);
        let correct = map
            .iter()
            .zip(target.pixels())
            .filter(|&(&s, p)| (s % 80 >= 40) == (p[1] > 70))
            .count();
        assert!(correct * 100 >= map.len() * 95);
    }

    #[test]
    fn same_brightness_colors_remain_distinct() {
        let src = RgbImage::from_fn(48, 32, |x, _| {
            if x < 24 {
                Rgb([200, 0, 0])
            } else {
                Rgb([0, 102, 0])
            }
        });
        let target = image::imageops::flip_horizontal(&src);
        let map = assign(&src, &target);
        let wrong = map
            .iter()
            .enumerate()
            .filter(|&(i, &s)| (s % 48 < 24) == (i % 48 < 24))
            .count();
        assert!(wrong * 100 < map.len() * 2);
    }
}
