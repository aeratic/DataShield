//! The user's default browser and the FAMILY it belongs to (which extension
//! store fits it). Three small parsers over what each platform stores (an XDG
//! `.desktop` name, a LaunchServices plist, a registry ProgId), pure and
//! unit-tested with fixtures; [`default_browser`] runs the platform tool.
//! Shared by the TUI and the GUI.

#[allow(unused_imports)]
use std::process::Command;

/// The lineage a browser belongs to — what its extension store is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BrowserFamily {
    /// Firefox and its forks (Zen, LibreWolf, Waterfox, Floorp…): Mozilla add-ons.
    Gecko,
    /// Chrome, Chromium, Brave, Edge, Vivaldi, Opera, Arc…: the Chrome Web Store.
    Chromium,
    /// Safari: a different packaging entirely (out of scope for the extension).
    Safari,
    Unknown,
}

impl BrowserFamily {
    /// The family's name for a settings row, untranslated on purpose: it is a
    /// product name, the same word in every language.
    pub fn label(self) -> &'static str {
        match self {
            BrowserFamily::Gecko => "Firefox",
            BrowserFamily::Chromium => "Chrome",
            BrowserFamily::Safari => "Safari",
            BrowserFamily::Unknown => "?",
        }
    }
}

/// What the desktop said its default browser is.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DefaultBrowser {
    /// A readable name — `zen`, `firefox`, `brave-browser`, `com.google.Chrome`,
    /// `BraveHTML` — whatever the platform spelled it as, trimmed of `.desktop`.
    pub name: String,
    pub family: BrowserFamily,
}

/// Classifies a browser from any of the identifiers the three platforms hand
/// out: a `.desktop` file name, a macOS bundle id, a Windows ProgId or a plain
/// executable name. Case-insensitive substring tests — the identifiers are
/// free-form, and every fork keeps its parent's name somewhere in them.
pub fn classify(ident: &str) -> BrowserFamily {
    let id = ident.to_ascii_lowercase();
    const GECKO: [&str; 8] =
        ["firefox", "zen", "librewolf", "waterfox", "floorp", "mozilla", "tor browser", "mullvad"];
    const CHROMIUM: [&str; 9] =
        ["chrom", "brave", "edge", "vivaldi", "opera", "arc", "thorium", "ungoogled", "yandex"];
    if id.contains("safari") {
        return BrowserFamily::Safari;
    }
    if GECKO.iter().any(|k| id.contains(k)) {
        return BrowserFamily::Gecko;
    }
    if CHROMIUM.iter().any(|k| id.contains(k)) {
        return BrowserFamily::Chromium;
    }
    BrowserFamily::Unknown
}

/// Linux: the `.desktop` entry `xdg-settings get default-web-browser` prints
/// (`zen.desktop`, `firefox.desktop`, `brave-browser.desktop`…).
pub fn parse_xdg(output: &str) -> Option<DefaultBrowser> {
    let line = output.lines().map(str::trim).find(|l| !l.is_empty())?;
    let name = line.strip_suffix(".desktop").unwrap_or(line).to_string();
    Some(DefaultBrowser { family: classify(&name), name })
}

/// macOS: the LaunchServices handlers plist (converted to JSON with
/// `plutil -convert json -o - <file>`): the entry whose `LSHandlerURLScheme`
/// is `http` names the bundle id under `LSHandlerRoleAll`.
pub fn parse_launchservices_json(json: &str) -> Option<DefaultBrowser> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    let handlers = value.get("LSHandlers")?.as_array()?;
    let bundle = handlers
        .iter()
        .find(|h| h.get("LSHandlerURLScheme").and_then(|s| s.as_str()) == Some("http"))
        .and_then(|h| {
            h.get("LSHandlerRoleAll")
                .or_else(|| h.get("LSHandlerRoleViewer"))
                .and_then(|s| s.as_str())
        })?;
    Some(DefaultBrowser { family: classify(bundle), name: bundle.to_string() })
}

/// Windows: the `ProgId` value of
/// `HKCU\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\http\UserChoice`
/// as `reg query` prints it (`    ProgId    REG_SZ    BraveHTML`).
pub fn parse_reg_query(output: &str) -> Option<DefaultBrowser> {
    let line = output.lines().find(|l| l.trim_start().starts_with("ProgId"))?;
    let progid = line.split_whitespace().nth(2)?;
    Some(DefaultBrowser { family: classify(progid), name: progid.to_string() })
}

/// The desktop's default browser, as far as this platform will say. `None`
/// when the question cannot be asked (tool missing, nothing configured).
pub fn default_browser() -> Option<DefaultBrowser> {
    #[cfg(target_os = "linux")]
    {
        let out = Command::new("xdg-settings").args(["get", "default-web-browser"]).output().ok()?;
        return parse_xdg(&String::from_utf8_lossy(&out.stdout));
    }
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var_os("HOME")?;
        let plist = std::path::PathBuf::from(home)
            .join("Library/Preferences/com.apple.LaunchServices/com.apple.launchservices.secure.plist");
        let out = Command::new("plutil")
            .args(["-convert", "json", "-o", "-"])
            .arg(&plist)
            .output()
            .ok()?;
        return parse_launchservices_json(&String::from_utf8_lossy(&out.stdout)).or(Some(
            DefaultBrowser { name: "Safari".to_string(), family: BrowserFamily::Safari },
        ));
    }
    #[cfg(target_os = "windows")]
    {
        let out = Command::new("reg")
            .args([
                "query",
                r"HKCU\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\http\UserChoice",
                "/v",
                "ProgId",
            ])
            .output()
            .ok()?;
        return parse_reg_query(&String::from_utf8_lossy(&out.stdout));
    }
    #[allow(unreachable_code)]
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_known_browser_lands_in_its_family() {
        for (ident, family) in [
            ("zen.desktop", BrowserFamily::Gecko),
            ("firefox", BrowserFamily::Gecko),
            ("org.mozilla.firefox", BrowserFamily::Gecko),
            ("librewolf.desktop", BrowserFamily::Gecko),
            ("FirefoxURL-308046B0AF4A39CB", BrowserFamily::Gecko),
            ("brave-browser.desktop", BrowserFamily::Chromium),
            ("BraveHTML", BrowserFamily::Chromium),
            ("google-chrome.desktop", BrowserFamily::Chromium),
            ("com.google.Chrome", BrowserFamily::Chromium),
            ("ChromeHTML", BrowserFamily::Chromium),
            ("chromium.desktop", BrowserFamily::Chromium),
            ("microsoft-edge.desktop", BrowserFamily::Chromium),
            ("MSEdgeHTM", BrowserFamily::Chromium),
            ("vivaldi-stable.desktop", BrowserFamily::Chromium),
            ("com.apple.Safari", BrowserFamily::Safari),
            ("org.gnome.Epiphany", BrowserFamily::Unknown),
            ("", BrowserFamily::Unknown),
        ] {
            assert_eq!(classify(ident), family, "{ident}");
        }
    }

    #[test]
    fn the_three_platform_formats_parse() {
        let xdg = parse_xdg("zen.desktop\n").expect("xdg");
        assert_eq!(xdg.name, "zen");
        assert_eq!(xdg.family, BrowserFamily::Gecko);
        assert!(parse_xdg("\n  \n").is_none(), "nothing configured");

        let plist = r#"{"LSHandlers":[
            {"LSHandlerURLScheme":"mailto","LSHandlerRoleAll":"com.apple.mail"},
            {"LSHandlerURLScheme":"http","LSHandlerRoleAll":"com.brave.browser"}
        ]}"#;
        let mac = parse_launchservices_json(plist).expect("plist");
        assert_eq!(mac.name, "com.brave.browser");
        assert_eq!(mac.family, BrowserFamily::Chromium);
        assert!(parse_launchservices_json("{}").is_none());
        assert!(parse_launchservices_json("not json").is_none());

        let reg = "\r\nHKEY_CURRENT_USER\\...\\UserChoice\r\n    ProgId    REG_SZ    FirefoxURL-308046B0AF4A39CB\r\n\r\n";
        let win = parse_reg_query(reg).expect("reg");
        assert_eq!(win.name, "FirefoxURL-308046B0AF4A39CB");
        assert_eq!(win.family, BrowserFamily::Gecko);
        assert!(parse_reg_query("ERROR: The system was unable to find the specified registry key").is_none());
    }

    #[test]
    fn the_family_label_is_a_product_name() {
        assert_eq!(BrowserFamily::Gecko.label(), "Firefox");
        assert_eq!(BrowserFamily::Chromium.label(), "Chrome");
    }
}
