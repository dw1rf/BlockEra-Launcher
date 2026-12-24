//! Validate launcher-owned relative paths before touching the filesystem.
use std::{
    io,
    path::{Path, PathBuf},
};

fn invalid_path() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "Invalid launcher-relative path")
}

/// The same identifier must be safe on Windows, macOS and Linux.
pub fn validate_component(name: &str) -> io::Result<()> {
    let device = name.split('.').next().unwrap_or_default().to_ascii_uppercase();
    let reserved = matches!(device.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
        || ["COM", "LPT"].iter().any(|prefix| {
            device.strip_prefix(*prefix).is_some_and(|number| {
                matches!(number, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³")
            })
        });
    if name.is_empty()
        || name == "."
        || name == ".."
        || reserved
        || name.ends_with('.')
        || name.ends_with(' ')
        || name.chars().any(|c| {
            matches!(c, '/' | '\\' | ':' | '\0' | '<' | '>' | '"' | '|' | '?' | '*') || c.is_control()
        })
    {
        return Err(invalid_path());
    }
    Ok(())
}

pub fn validate_relative(relative: &str) -> io::Result<()> {
    for component in relative.split('/') {
        validate_component(component)?;
    }
    Ok(())
}

pub fn is_link(metadata: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // FILE_ATTRIBUTE_REPARSE_POINT also covers NTFS directory junctions.
        if metadata.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    metadata.file_type().is_symlink()
}

/// Resolve below a trusted existing root, rejecting existing symlinks/junctions
/// along the entire child path. Missing leaf/parent is allowed only for creation.
/// Call immediately before the operation; this is not a race-proof OS sandbox.
pub fn checked_child(root: &Path, relative: &str, allow_missing: bool) -> io::Result<PathBuf> {
    validate_relative(relative)?;
    let mut path = dunce::canonicalize(root)?;
    if !path.is_dir() {
        return Err(invalid_path());
    }
    for component in relative.split('/') {
        path.push(component);
        match std::fs::symlink_metadata(&path) {
            Ok(metadata) if is_link(&metadata) => return Err(invalid_path()),
            Ok(_) => {}
            Err(error) if allow_missing && error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_paths_are_portable_and_cannot_escape() {
        for valid in ["Example profile", "Мой мир", "mods/example.jar", "config/nested/file.json"] {
            validate_relative(valid).unwrap();
        }
        for invalid in ["", ".", "..", "../outside", "/absolute", "C:/outside", "a/../outside", "a//b", "a\\b", "a/./b", "a/b:stream", "NUL.txt", "com1.xyz", "file. "] {
            assert!(validate_relative(invalid).is_err(), "accepted invalid path: {invalid}");
        }
    }

    #[test]
    fn checked_child_allows_creation_but_rejects_missing_reads() {
        let root = tempfile::tempdir().unwrap();
        assert!(checked_child(root.path(), "mods/new.jar", false).is_err());
        let child = checked_child(root.path(), "mods/new.jar", true).unwrap();
        assert!(child.starts_with(dunce::canonicalize(root.path()).unwrap()));
        std::fs::create_dir_all(child.parent().unwrap()).unwrap();
        std::fs::write(&child, b"test").unwrap();
        assert_eq!(checked_child(root.path(), "mods/new.jar", false).unwrap(), child);
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinks_in_leaf_and_parent_even_for_new_files() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let sentinel = outside.path().join("sentinel.txt");
        std::fs::write(&sentinel, b"untouched").unwrap();
        std::os::unix::fs::symlink(outside.path(), root.path().join("linked")).unwrap();
        std::os::unix::fs::symlink(&sentinel, root.path().join("leaf")).unwrap();
        assert!(checked_child(root.path(), "linked/new.txt", true).is_err());
        assert!(checked_child(root.path(), "leaf", false).is_err());
        assert_eq!(std::fs::read(sentinel).unwrap(), b"untouched");
    }
}
