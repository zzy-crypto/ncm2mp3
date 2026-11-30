//! File discovery and conversion for the desktop application.

use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::cli::ConflictStrategy;
use crate::i18n::ZH;
use crate::pipeline::{
    collect_from_path, has_ncm_extension, process_file, FileOptions, Outcome, SkipReason,
};

/// Result of converting a single file to its original audio format.
pub enum FileResult {
    /// The audio was written. A tagging failure is reported as a warning.
    Written {
        path: PathBuf,
        tag_warning: Option<String>,
    },
    /// The destination path was already in use.
    Skipped(PathBuf),
}

/// What the desktop application does when an audio file already exists.
#[derive(Clone, Copy, Default)]
pub enum ExistingFile {
    #[default]
    Skip,
    Rename,
}

/// Find NCM files in a directory or check a single selected file.
pub fn find_files(source: &Path, recursive: bool) -> Result<Vec<PathBuf>> {
    let mut files = collect_from_path(source, recursive, &ZH)?;
    files.retain(|path| has_ncm_extension(path));
    files.sort_unstable();
    Ok(files)
}

/// Convert one file, preserving its name, tags, and embedded cover when supported.
/// With no output override, the audio is written alongside the input file.
/// An existing destination is left intact.
pub fn convert_file(
    input: &Path,
    output_directory: Option<&Path>,
    existing: ExistingFile,
) -> Result<FileResult> {
    let options = FileOptions {
        output: output_directory,
        template: None,
        format: &[],
        no_tag: false,
        folder: false,
        on_conflict: match existing {
            ExistingFile::Skip => ConflictStrategy::Skip,
            ExistingFile::Rename => ConflictStrategy::Rename,
        },
        dry_run: false,
        strings: &ZH,
    };
    let result = match process_file(input, &options)? {
        Outcome::Written {
            path, tag_warning, ..
        } => FileResult::Written {
            path,
            tag_warning: tag_warning.map(|error| format!("{error:#}")),
        },
        Outcome::Skipped(SkipReason::Existing(path)) => FileResult::Skipped(path),
        _ => unreachable!("desktop conversion always writes unless the destination is taken"),
    };
    Ok(result)
}
