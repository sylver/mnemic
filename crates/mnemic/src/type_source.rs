//! User-facing git source parser for `type add`.

#[derive(Debug, PartialEq, Eq)]
pub enum TypeSource {
    Official(String),
    Git(GitSource),
}

#[derive(Debug, PartialEq, Eq)]
pub struct GitSource {
    pub url: String,
    pub git_ref: Option<String>,
    /// Package directory inside the repository. Empty is the repository root.
    pub path: String,
    pub trust: bool,
}

pub fn parse(
    source: &str,
    git_ref: Option<&str>,
    path: Option<&str>,
    trust: bool,
) -> Result<TypeSource, String> {
    if mnemic_core::is_type_name(source) {
        if git_ref.is_some() || path.is_some() || trust {
            return Err("a plain type name does not take --ref, --path, or --trust".to_string());
        }
        return Ok(TypeSource::Official(source.to_string()));
    }
    if source.starts_with('-') {
        return Err("a git source must not start with -".to_string());
    }
    if has_password(source) {
        return Err("a git url must not contain a password".to_string());
    }
    let (url, inline_ref) = split_inline_ref(source);
    if inline_ref.is_some() && git_ref.is_some() {
        return Err("pass the ref either as @ref or as --ref, not both".to_string());
    }
    let git_ref = match git_ref.or(inline_ref.as_deref()) {
        None => None,
        Some(value) if value.is_empty() || value.starts_with('-') => {
            return Err("a ref must not be empty or start with -".to_string());
        }
        Some(value) => Some(value.to_string()),
    };
    let path = match path {
        None => String::new(),
        Some(value) => {
            validate_path(value)?;
            value.to_string()
        }
    };
    if !scheme_allowed(&url) {
        return Err(
            "a git source must be https://, ssh://, or scp-style git@host:path".to_string(),
        );
    }
    Ok(TypeSource::Git(GitSource {
        url,
        git_ref,
        path,
        trust,
    }))
}

fn split_inline_ref(source: &str) -> (String, Option<String>) {
    let Some(index) = source.rfind('@') else {
        return (source.to_string(), None);
    };
    let (url, rest) = source.split_at(index);
    let git_ref = &rest[1..];
    if !url.is_empty() && !git_ref.is_empty() && !git_ref.contains('/') && !git_ref.contains(':') {
        return (url.to_string(), Some(git_ref.to_string()));
    }
    (source.to_string(), None)
}

fn validate_path(path: &str) -> Result<(), String> {
    if path.is_empty()
        || path.starts_with('-')
        || path.starts_with('/')
        || path.contains('\\')
        || path
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err("--path must be a relative directory inside the repository".to_string());
    }
    Ok(())
}

/// A password is userinfo containing `:` in the authority of the raw source.
/// Checked before `@ref` splitting, so `https://user:secret@host` is not read as
/// a URL of `https://user:secret` plus a ref.
fn has_password(raw: &str) -> bool {
    let Some((_, after_scheme)) = raw.split_once("://") else {
        return false;
    };
    let authority = after_scheme
        .split(['/', '?', '#', ' ', '\t'])
        .next()
        .unwrap_or(after_scheme);
    match authority.rsplit_once('@') {
        Some((userinfo, _)) => userinfo.contains(':'),
        None => false,
    }
}

fn scheme_allowed(url: &str) -> bool {
    if url.starts_with("https://") || url.starts_with("ssh://") {
        return true;
    }
    if url.starts_with("file://") {
        return file_source_allowed();
    }
    is_scp(url)
}

fn is_scp(url: &str) -> bool {
    if url.contains("://") {
        return false;
    }
    let Some((user, rest)) = url.split_once('@') else {
        return false;
    };
    if user.is_empty() || user.contains(':') || user.contains('/') {
        return false;
    }
    let Some((host, path)) = rest.split_once(':') else {
        return false;
    };
    !host.is_empty() && !host.contains('/') && !host.contains('@') && !path.is_empty()
}

fn file_source_allowed() -> bool {
    #[cfg(debug_assertions)]
    {
        std::env::var_os("MNEMIC_ALLOW_FILE_SOURCE").is_some_and(|value| value == "1")
    }
    #[cfg(not(debug_assertions))]
    {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scp_and_userinfo_have_no_inline_ref() {
        let (url, git_ref) = split_inline_ref("git@host:o/r.git");
        assert_eq!(url, "git@host:o/r.git");
        assert!(git_ref.is_none());
        let (url, git_ref) = split_inline_ref("https://user@host/o/r");
        assert_eq!(url, "https://user@host/o/r");
        assert!(git_ref.is_none());
        let (url, git_ref) = split_inline_ref("https://host/o/r.git@v1");
        assert_eq!(url, "https://host/o/r.git");
        assert_eq!(git_ref.as_deref(), Some("v1"));
    }

    #[test]
    fn password_and_bad_schemes_are_rejected() {
        assert!(parse("https://user:secret@host/r.git", None, None, false).is_err());
        assert!(parse("https://user:secret@example.com", None, None, false).is_err());
        assert!(parse(
            "https://user:secret@example.com%2Forg%2Fr.git",
            None,
            None,
            false
        )
        .is_err());
        assert!(parse("ssh://user:secret@example.com", None, None, false).is_err());
        let err = parse("https://user:secret@example.com", None, None, false).unwrap_err();
        assert!(!err.contains("secret"));
        assert!(parse("/tmp/repo", None, None, false).is_err());
        assert!(parse("./x", None, None, false).is_err());
        assert!(parse("http://example.org/r.git", None, None, false).is_err());
        assert!(parse("git://host/r", None, None, false).is_err());
        assert!(parse("ext::sh", None, None, false).is_err());
        assert!(parse("-u", None, None, false).is_err());
        assert!(parse(
            "https://host/r.git",
            Some("--upload-pack=evil"),
            None,
            false
        )
        .is_err());
        assert!(parse("https://host/r.git@v1", Some("v1"), None, false).is_err());
        assert!(parse("https://host/r.git", None, Some("../x"), false).is_err());
        assert!(parse("file:///tmp/repo", None, None, false).is_err());
    }
}
