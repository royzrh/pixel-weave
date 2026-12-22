use crate::{motion::Motion, pixels, scale};
use image::{RgbImage, imageops::crop_imm};
#[cfg(test)]
use std::path::Path;
use std::time::Instant;
#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Pair,
    Palette,
    Shuffle,
}
#[cfg(test)]
pub fn test_image() -> RgbImage {
    RgbImage::from_fn(256, 256, |x, y| {
        image::Rgb([x as u8, y as u8, (x ^ y) as u8])
    })
}
pub fn fit(img: &RgbImage, max: u32) -> RgbImage {
    let (w, h) = img.dimensions();
    let d = w.max(h) as u64;
    if d <= max as u64 {
        return img.clone();
    }
    let len = |n: u32| (((n as u64 * max as u64 + d / 2) / d) as u32).max(1);
    scale::resize(img, len(w), len(h))
}
pub fn crop(img: &RgbImage, w: u32, h: u32) -> RgbImage {
    let (iw, ih) = img.dimensions();
    let cw = iw.min((ih * w / h).max(1));
    let ch = ih.min((iw * h / w).max(1));
    let cut = crop_imm(img, (iw - cw) / 2, (ih - ch) / 2, cw, ch).to_image();
    scale::resize(&cut, w, h)
}
pub struct Work {
    pub result: RgbImage,
    pub auxiliary: Option<RgbImage>,
    pub motion: Motion,
    pub ms: f64,
}
pub fn process(src: Option<&RgbImage>, goal: &RgbImage, mode: Mode, side: u32, seed: u32) -> Work {
    let (result, auxiliary, ms) = match mode {
        Mode::Pair => {
            let input = fit(
                src.expect("pair mode requires a source image"),
                crate::film::EDGE,
            );
            let target = crop(goal, input.width(), input.height());
            let now = Instant::now();
            let film = crate::film::Film::new(&input, &target);
            let result = film.frame(1.);
            let auxiliary = Some(film.grid());
            return Work {
                result,
                auxiliary,
                motion: Motion::Film(film),
                ms: now.elapsed().as_secs_f64() * 1000.,
            };
        }
        Mode::Shuffle => {
            let target = fit(goal, 4096);
            let now = Instant::now();
            let p = pixels::permutation(target.as_raw().len() / 3, seed);
            let scrambled = pixels::scatter(&target, &p);
            let recovered = pixels::restore(&scrambled, &p);
            (
                recovered,
                Some(scrambled),
                now.elapsed().as_secs_f64() * 1000.,
            )
        }
        Mode::Palette => {
            let target = crop(goal, side, side);
            let now = Instant::now();
            let result = pixels::palette(&target);
            (
                result,
                Some(pixels::hilbert(side)),
                now.elapsed().as_secs_f64() * 1000.,
            )
        }
    };
    let motion = Motion::Classic(crate::motion::Classic::new(
        &result,
        auxiliary.as_ref().unwrap(),
        mode,
        seed,
    ));
    Work {
        result,
        auxiliary,
        motion,
        ms,
    }
}
#[test]
fn verify_full() {
    let img = test_image();
    for side in [128, 512, 1024, 4096] {
        let now = Instant::now();
        let a = process(None, &img, Mode::Palette, side, 1);
        println!(
            "size={side} core={:.2}ms total={:.2}ms",
            a.ms,
            now.elapsed().as_secs_f64() * 1e3
        );
        let mut used = vec![false; 1 << 24];
        for p in a.result.pixels() {
            let [r, g, b] = p.0;
            let i = u32::from_be_bytes([0, r, g, b]) as usize;
            assert!(!used[i]);
            used[i] = true;
        }
        assert_eq!(used.iter().filter(|&&p| p).count() as u32, side * side);
        let initial = a.auxiliary.as_ref().unwrap();
        for p in initial.pixels() {
            let [r, g, b] = p.0;
            let i = u32::from_be_bytes([0, r, g, b]) as usize;
            assert!(used[i]);
            used[i] = false;
        }
        assert!(!used.contains(&true));
        if side == 128 {
            let map = pixels::preview_order(initial, &a.result);
            assert_eq!(pixels::restore(initial, &map), a.result);
        }
        if let Ok(dir) = std::env::var("PIXEL_TEST") {
            let dest = Path::new(&dir);
            initial
                .save(dest.join(format!("hilbert-{side}.png")))
                .unwrap();
            if side == 4096 {
                a.result.save(dest.join("all.png")).unwrap();
            }
            if side == 512 {
                a.result.save(dest.join("result.png")).unwrap();
                for (k, v) in [0., 0.25, 0.5, 0.85].into_iter().enumerate() {
                    a.motion
                        .frame(v)
                        .save(dest.join(format!("m{k}.png")))
                        .unwrap();
                }
                a.motion.export(&dest.join("preview.mp4"), 8, 120).unwrap();
            }
        }
    }
    let b = process(None, &img, Mode::Shuffle, 512, 987);
    if let Ok(dir) = std::env::var("PIXEL_TEST") {
        let dest = Path::new(&dir);
        b.result.save(dest.join("recovered.png")).unwrap();
        img.save(dest.join("original.png")).unwrap();
        b.auxiliary
            .as_ref()
            .unwrap()
            .save(dest.join("scrambled.png"))
            .unwrap();
        b.motion.export(&dest.join("restore.mp4"), 8, 60).unwrap();
        let loaded = crate::inputs::load(&dest.join("recovered.png")).unwrap();
        assert_eq!(loaded, img);
    }
    assert_eq!(img, b.result);
    assert_ne!(img, *b.auxiliary.as_ref().unwrap());
}

#[test]
fn pair() {
    let dst = test_image();
    let src = image::imageops::flip_horizontal(&dst);
    let now = Instant::now();
    let work = process(Some(&src), &dst, Mode::Pair, 512, 999);
    println!(
        "pair core={:.1}ms total={:.1}ms",
        work.ms,
        now.elapsed().as_secs_f64() * 1000.
    );
    let values = |img: &RgbImage| {
        let mut v: Vec<_> = img.pixels().map(|p| p.0).collect();
        v.sort_unstable();
        v
    };
    let a = fit(&src, crate::film::EDGE);
    let b = fit(&dst, crate::film::EDGE);
    let grid = work.auxiliary.as_ref().unwrap();
    assert_eq!(values(&a), values(grid));
    assert_eq!(work.result, work.motion.frame(1.));
    assert_eq!(grid.dimensions(), (192, 192));
    assert_eq!(work.result.dimensions(), (1152, 1152));
    let mse = |img: &RgbImage| {
        img.as_raw()
            .iter()
            .zip(b.as_raw())
            .map(|(a, b)| (*a as f64 - *b as f64).powi(2))
            .sum::<f64>()
            / img.as_raw().len() as f64
    };
    println!("MSE {:.1} -> {:.1}", mse(&a), mse(grid));
    assert!(mse(grid) < mse(&a));
    let palette: std::collections::HashSet<_> = values(&a).into_iter().collect();
    for t in [0., 0.12, 0.5, 0.85, 0.999, 1.] {
        assert!(
            work.motion
                .frame(t)
                .pixels()
                .all(|p| palette.contains(&p.0))
        );
    }
    for (w, h) in [(373, 129), (128, 128), (1, 33), (1, 1), (17, 29)] {
        let a = scale::resize(&src, w, h);
        let b = process(Some(&a), &dst, Mode::Pair, 512, 123);
        let small = fit(&a, crate::film::EDGE);
        assert_eq!(values(&small), values(b.auxiliary.as_ref().unwrap()));
        let id = process(Some(&small), &small, Mode::Pair, 512, 123);
        assert_eq!(id.auxiliary.unwrap(), small);
        b.motion.frame(0.4);
    }
    if let Ok(dir) = std::env::var("PIXEL_TEST") {
        let out = Path::new(&dir);
        work.result.save(out.join("pair.png")).unwrap();
        work.motion.export(&out.join("pair.mp4"), 8, 120).unwrap();
    }
}
