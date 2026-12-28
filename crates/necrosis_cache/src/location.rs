//! Where the cache is.

use std::ffi::OsString;
use std::io;
use std::path::PathBuf;

/// The folder of the cache for the environment that `variable` reads, or
/// `None` without a home folder. An empty variable counts as unset.
pub fn locate(
    variable: impl Fn(&str) -> Option<OsString>,
    mac: bool,
) -> io::Result<Option<PathBuf>> {
    let folder = |name| {
        variable(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    if let Some(own) = folder("NECROSIS_CACHE_DIR") {
        if own.is_relative() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "NECROSIS_CACHE_DIR must be an absolute path, not {}",
                    own.display()
                ),
            ));
        }
        return Ok(Some(own));
    }
    if let Some(xdg) = folder("XDG_CACHE_HOME").filter(|path| path.is_absolute()) {
        return Ok(Some(xdg.join("necrosis")));
    }
    let caches = if mac { "Library/Caches" } else { ".cache" };
    Ok(folder("HOME")
        .filter(|path| path.is_absolute())
        .map(|home| home.join(caches).join("necrosis")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
        |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| OsString::from(value))
        }
    }

    #[test]
    fn our_variable_comes_first_then_xdg_then_home() -> io::Result<()> {
        assert_eq!(
            locate(vars(&[("NECROSIS_CACHE_DIR", "/a"), ("HOME", "/h")]), true)?,
            Some("/a".into())
        );
        assert_eq!(
            locate(vars(&[("NECROSIS_CACHE_DIR", ""), ("HOME", "/h")]), true)?,
            Some("/h/Library/Caches/necrosis".into())
        );
        assert_eq!(
            locate(vars(&[("XDG_CACHE_HOME", "/x"), ("HOME", "/h")]), true)?,
            Some("/x/necrosis".into())
        );
        assert_eq!(
            locate(vars(&[("XDG_CACHE_HOME", "x"), ("HOME", "/h")]), false)?,
            Some("/h/.cache/necrosis".into())
        );
        Ok(())
    }

    #[test]
    fn without_a_home_folder_there_is_none() -> io::Result<()> {
        assert_eq!(locate(vars(&[]), false)?, None);
        assert_eq!(locate(vars(&[("HOME", "")]), false)?, None);
        assert_eq!(locate(vars(&[("HOME", "h")]), false)?, None);
        Ok(())
    }

    #[test]
    fn a_relative_folder_of_our_own_is_an_error() {
        let error = locate(vars(&[("NECROSIS_CACHE_DIR", "a")]), false).unwrap_err();
        assert_eq!(
            error.to_string(),
            "NECROSIS_CACHE_DIR must be an absolute path, not a"
        );
    }
}
