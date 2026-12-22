use std::{
    fs, io,
    path::{Path, PathBuf},
};

// Keep the original filename so existing MP4 preferences also apply to PNG.
pub fn save_folder_file() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(target_os = "macos")]
    let base = std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join("Library/Application Support"));
    base.filter(|base| base.is_absolute())
        .map(|base| base.join("PixelWeave").join("mp4-folder.txt"))
}

pub fn load_folder(file: &Path) -> Option<PathBuf> {
    let folder = PathBuf::from(fs::read_to_string(file).ok()?);
    (folder.is_absolute() && folder.is_dir()).then_some(folder)
}

pub fn save_folder(file: &Path, folder: &Path) -> io::Result<()> {
    if !folder.is_absolute() || !folder.is_dir() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let value = folder.to_str().ok_or(io::ErrorKind::InvalidData)?;
    fs::create_dir_all(file.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
    // Replace the preference only after writing the complete new path.
    let temp = file.with_extension(format!("{}.tmp", std::process::id()));
    let result = fs::write(&temp, value).and_then(|_| fs::rename(&temp, file));
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_run_change_and_unavailable_folder() {
        let root = std::env::temp_dir().join(format!("weave-settings-{}", std::process::id()));
        let file = root.join("config").join("mp4-folder.txt");
        assert_eq!(load_folder(&file), None);
        assert!(!file.exists());
        let folder = root.join("视频 导出");
        fs::create_dir_all(&folder).unwrap();
        save_folder(&file, &root).unwrap();
        assert_eq!(load_folder(&file).as_ref(), Some(&root));
        save_folder(&file, &folder).unwrap();
        assert_eq!(load_folder(&file).as_ref(), Some(&folder));
        assert!(save_folder(&file, &root.join("missing")).is_err());
        assert_eq!(load_folder(&file).as_ref(), Some(&folder));
        fs::remove_dir(&folder).unwrap();
        assert_eq!(load_folder(&file), None);
        fs::write(&file, ".").unwrap();
        assert_eq!(load_folder(&file), None);
        fs::remove_file(&file).unwrap();
        fs::remove_dir(root.join("config")).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
