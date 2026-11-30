use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

#[derive(Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Preferences {
    pub recursive: bool,
    pub last_output: Option<PathBuf>,
}

pub fn path() -> Option<PathBuf> {
    let appdata = PathBuf::from(env::var_os("APPDATA")?);
    appdata
        .is_absolute()
        .then(|| appdata.join("ncm2mp3").join("desktop.toml"))
}

impl Preferences {
    pub fn load(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|contents| toml::from_str(&contents).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
        let name = path.file_name().ok_or("设置文件名无效")?;
        let directory = path.parent().ok_or("设置目录无效")?;
        let contents = toml::to_string(self)?;
        fs::create_dir_all(directory)?;
        let directory = fs::canonicalize(directory)?;
        let mut temporary = NamedTempFile::new_in(&directory)?;
        temporary.write_all(contents.as_bytes())?;
        temporary.flush()?;
        temporary.persist(directory.join(name))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_can_be_reloaded_and_replaced() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("设置").join("desktop.toml");
        let mut preferences = Preferences {
            recursive: true,
            last_output: Some(directory.path().join("音乐 输出")),
        };
        preferences.save(&path).unwrap();

        let stored = Preferences::load(&path);
        assert!(stored.recursive);
        assert_eq!(stored.last_output, preferences.last_output);

        preferences.recursive = false;
        preferences.save(&path).unwrap();
        assert!(!Preferences::load(&path).recursive);
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
    }
}
