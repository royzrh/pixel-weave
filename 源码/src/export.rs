use crate::{media::Encoder, motion::Motion, tr};
use image::RgbImage;
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
};

fn ffmpeg_command() -> Command {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let mut command = Command::new("ffmpeg.exe");
        command.creation_flags(0x08000000);
        command
    }
    #[cfg(target_os = "macos")]
    {
        // Finder-launched apps may not inherit the shell's Homebrew PATH.
        for path in [
            "/opt/homebrew/bin/ffmpeg",
            "/usr/local/bin/ffmpeg",
            "/opt/local/bin/ffmpeg",
        ] {
            if Path::new(path).is_file() {
                return Command::new(path);
            }
        }
        Command::new("ffmpeg")
    }
}

// Both encoders write a sibling file. Publish only after the container is
// finalized, even when replacing a previously saved animation.
struct Pending(PathBuf);
impl Pending {
    fn create(path: &Path) -> io::Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        for _ in 0..100 {
            let name = format!(
                ".weave-{}-{}.mp4",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            );
            let temp = path.with_file_name(name);
            if temp == path {
                continue;
            }
            match fs::File::create_new(&temp) {
                Ok(_) => return Ok(Self(temp)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(io::ErrorKind::AlreadyExists.into())
    }
}
impl Drop for Pending {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

struct Movie<'a> {
    motion: &'a Motion,
    first: RgbImage,
    last: RgbImage,
    seconds: u32,
    fps: u32,
}
impl Movie<'_> {
    fn frames<E>(
        &self,
        mut send: impl FnMut(u32, &RgbImage, bool) -> Result<(), E>,
    ) -> Result<(), E> {
        let lead = self.fps * 2 / 5;
        let moving = self.fps * self.seconds;
        for i in 0..moving + self.fps {
            let frame;
            let image = if i <= lead {
                &self.first
            } else if i >= lead + moving {
                &self.last
            } else {
                frame = self.motion.frame((i - lead) as f32 / moving as f32);
                &frame
            };
            let repeat = (i > 0 && i <= lead) || i > lead + moving;
            send(i, image, repeat)?;
        }
        Ok(())
    }

    fn native(&self, path: &Path) -> Result<(), i32> {
        let mut encoder = Encoder::open(path, self.first.dimensions(), self.fps)?;
        self.frames(|i, img, repeat| encoder.write(i, (!repeat).then_some(img)))?;
        encoder.finish()
    }

    fn ffmpeg(&self, path: &Path) -> Result<(), String> {
        let (w, h) = self.first.dimensions();
        let mut command = ffmpeg_command();
        let mut child = command
            .args([
                "-v",
                "error",
                "-y",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgb24",
                "-s",
                &format!("{w}x{h}"),
                "-r",
                &self.fps.to_string(),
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
                    "系统编码不可用，请安装 FFmpeg 或更换帧率",
                    "System encoder unavailable. Install FFmpeg or try another frame rate.",
                )
            })?;
        let mut stream = child.stdin.take().unwrap();
        let complete = self
            .frames(|_, img, _| stream.write_all(img.as_raw()))
            .is_ok();
        drop(stream);
        if child.wait().is_ok_and(|s| s.success()) && complete {
            Ok(())
        } else {
            Err(tr(
                "视频编码失败，请检查磁盘空间和 FFmpeg",
                "Encoding failed. Check free space and FFmpeg.",
            )
            .into())
        }
    }
}

// HRESULTs for access denied, missing paths, sharing violations and full disks.
// Retrying with another encoder cannot fix a storage problem.
fn storage_error(hr: i32) -> bool {
    matches!(
        hr as u32,
        0x80070002
            | 0x80070003
            | 0x80070005
            | 0x80070020
            | 0x80070021
            | 0x80070027
            | 0x80070070
            | 0x80030070
            | 0x80030005
    )
}

fn save(
    path: &Path,
    native: impl FnOnce(&Path) -> Result<(), i32>,
    fallback: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<(), String> {
    let error = tr(
        "写入失败，请检查保存位置和磁盘空间",
        "Cannot save. Check the folder and free space.",
    );
    let temp = Pending::create(path).map_err(|_| error)?;
    if let Err(hr) = native(&temp.0) {
        if storage_error(hr) {
            return Err(error.into());
        }
        #[cfg(test)]
        eprintln!("Native video encoder failed ({hr:#x}), trying FFmpeg");
        fallback(&temp.0)?;
    }
    fs::rename(&temp.0, path).map_err(|_| error.into())
}

impl Motion {
    pub fn export(&self, path: &Path, seconds: u32, fps: u32) -> Result<(), String> {
        let movie = Movie {
            motion: self,
            first: self.frame(0.),
            last: self.frame(1.),
            seconds,
            fps,
        };
        save(path, |p| movie.native(p), |p| movie.ffmpeg(p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fallback_and_save_failures() {
        let dir = std::env::temp_dir().join(format!("weave-export-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("重排动画.mp4");
        fs::write(&path, b"old").unwrap();
        assert!(
            save(
                &path,
                |_| Err(0x80070070u32 as i32),
                |_| panic!("disk full")
            )
            .is_err()
        );
        assert!(
            save(
                &path,
                |p| {
                    fs::write(p, b"partial").unwrap();
                    Err(-1)
                },
                |_| Err("missing".into())
            )
            .is_err()
        );
        assert_eq!(fs::read(&path).unwrap(), b"old");
        save(
            &path,
            |_| Err(-1),
            |p| {
                fs::write(p, b"backup").unwrap();
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"backup");
        save(
            &path,
            |p| {
                fs::write(p, b"native").unwrap();
                Ok(())
            },
            |_| panic!("unnecessary fallback"),
        )
        .unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"native");
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
