//! `datashield://login?host=<host>`: the browser extension opens this when a
//! login page finds DataShield closed. The app starts (or the running one is
//! brought forward by the single-instance plugin) and shows the vault picker
//! with the request, exactly like a `/login/wake` from the API server.

/// The host of a `datashield://login?host=…` URL, when it is a plain
/// hostname: lowercase letters, digits, dots and hyphens, at most 253
/// characters, no scheme, port or path. Anything else is ignored.
pub fn login_host(url: &str) -> Option<String> {
    let rest = url.strip_prefix("datashield://login")?;
    let query = rest.strip_prefix('/').unwrap_or(rest).strip_prefix('?')?;
    let query = query.split('#').next()?;
    let host = query.split('&').find_map(|kv| kv.strip_prefix("host="))?;
    let ok = !host.is_empty()
        && host.len() <= 253
        && host.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-')
        && !host.starts_with(['.', '-'])
        && !host.ends_with(['.', '-'])
        && !host.contains("..");
    ok.then(|| host.to_string())
}

#[cfg(test)]
mod tests {
    use super::login_host;

    #[test]
    fn only_a_plain_hostname_is_taken() {
        assert_eq!(login_host("datashield://login?host=accounts.google.com").as_deref(), Some("accounts.google.com"));
        assert_eq!(login_host("datashield://login/?host=github.com&x=1").as_deref(), Some("github.com"));
        assert_eq!(login_host("datashield://login?x=1&host=a-b.io#f").as_deref(), Some("a-b.io"));
        for bad in [
            "datashield://login",
            "datashield://login?host=",
            "datashield://login?host=Google.com",
            "datashield://login?host=https://google.com",
            "datashield://login?host=google.com/path",
            "datashield://login?host=google.com:443",
            "datashield://login?host=goo%67le.com",
            "datashield://login?host=.google.com",
            "datashield://login?host=a..b",
            "datashield://other?host=google.com",
            "https://login?host=google.com",
        ] {
            assert_eq!(login_host(bad), None, "{bad}");
        }
        assert_eq!(login_host(&format!("datashield://login?host={}", "a".repeat(254))), None);
        assert!(login_host(&format!("datashield://login?host={}", "a".repeat(253))).is_some());
    }
}
