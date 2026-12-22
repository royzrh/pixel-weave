//! 并行缩放。放大时双线性插值，缩小时对覆盖的像素按面积积分。
use image::RgbImage;
use rayon::prelude::*;

fn spans(n: u32, m: u32) -> Vec<Vec<(usize, f32)>> {
    let ratio = n as f64 / m as f64;
    (0..m)
        .map(|i| {
            if n == m {
                return vec![(i as usize, 1.)];
            }
            if m > n {
                let x = ((i as f64 + 0.5) * ratio - 0.5).max(0.);
                let k = x.floor() as usize;
                let t = x.fract() as f32;
                return vec![(k, 1. - t), ((k + 1).min(n as usize - 1), t)];
            }
            let l = i as f64 * ratio;
            let r = (i + 1) as f64 * ratio;
            (l.floor() as usize..(r.ceil() as usize).min(n as usize))
                .map(|j| {
                    let a = (j as f64).max(l);
                    let b = ((j + 1) as f64).min(r);
                    (j, ((b - a) / ratio) as f32)
                })
                .collect()
        })
        .collect()
}

pub fn resize(img: &RgbImage, w: u32, h: u32) -> RgbImage {
    if img.dimensions() == (w, h) {
        return img.clone();
    }
    let xs = spans(img.width(), w);
    let ys = spans(img.height(), h);
    let stride = img.width() as usize * 3;
    let mut out = RgbImage::new(w, h);
    out.as_mut()
        .par_chunks_mut(w as usize * 3)
        .zip(&ys)
        .for_each(|(row, yspan)| {
            for (pixel, xspan) in row.chunks_exact_mut(3).zip(&xs) {
                let mut sum = [0f32; 3];
                for &(y, wy) in yspan {
                    let line = &img.as_raw()[y * stride..(y + 1) * stride];
                    for &(x, wx) in xspan {
                        let weight = wx * wy;
                        for c in 0..3 {
                            sum[c] += line[x * 3 + c] as f32 * weight;
                        }
                    }
                }
                for c in 0..3 {
                    pixel[c] = (sum[c] + 0.5) as u8;
                }
            }
        });
    out
}
