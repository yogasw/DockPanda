//! Contents of the OS shortcuts that launch DockPanda straight into a saved
//! app: a Windows Internet Shortcut, a Linux desktop entry and a macOS
//! `.webloc`. The host writes the files; this module only builds their text so
//! the formats are unit-tested without a GUI.
//!
//! Every shortcut opens `dockpanda://open?shortcut=<id>`, so renaming the app
//! or changing its address never breaks an existing OS shortcut.

use uuid::Uuid;

/// The link an OS shortcut opens for a saved app.
pub fn shortcut_link(id: Uuid) -> String {
    format!("dockpanda://open?shortcut={id}")
}

/// A file name (without extension) that is valid on Windows, macOS and Linux.
pub fn file_stem(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|ch| {
            if ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
            {
                '-'
            } else {
                ch
            }
        })
        .collect();
    let trimmed: String = cleaned.trim().trim_matches('.').chars().take(60).collect();
    let trimmed = trimmed.trim();
    let reserved = ["con", "prn", "aux", "nul"];
    if trimmed.is_empty() || reserved.contains(&trimmed.to_ascii_lowercase().as_str()) {
        "DockPanda app".to_owned()
    } else {
        trimmed.to_owned()
    }
}

/// Windows Internet Shortcut (`.url`): double-click opens the link, the icon is
/// the DockPanda executable's own.
pub fn windows_url_file(link: &str, icon_file: &str) -> String {
    format!("[InternetShortcut]\r\nURL={link}\r\nIconFile={icon_file}\r\nIconIndex=0\r\n")
}

/// Quotes one argument for a desktop entry `Exec` line (Desktop Entry
/// Specification: double quotes, with `"`, `` ` ``, `$` and `\` escaped, and
/// `%` doubled so it is not read as a field code).
fn exec_arg(arg: &str) -> String {
    let mut out = String::from("\"");
    for ch in arg.chars() {
        match ch {
            '"' | '`' | '$' | '\\' => {
                out.push('\\');
                out.push(ch);
            }
            '%' => out.push_str("%%"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

/// Linux desktop entry (`.desktop`). `icon` is an absolute image path or an
/// icon theme name.
pub fn linux_desktop_entry(name: &str, exe: &str, link: &str, icon: &str) -> String {
    let name: String = name.chars().filter(|ch| !ch.is_control()).collect();
    let icon: String = icon.chars().filter(|ch| !ch.is_control()).collect();
    format!(
        "[Desktop Entry]\nType=Application\nVersion=1.0\nName={name}\nComment=Open {name} in DockPanda\nExec={} {}\nIcon={icon}\nTerminal=false\nCategories=Network;\n",
        exec_arg(exe),
        exec_arg(link)
    )
}

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// macOS internet location (`.webloc`).
pub fn macos_webloc(link: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n\t<key>URL</key>\n\t<string>{}</string>\n</dict>\n</plist>\n",
        xml_escape(link)
    )
}

/// The bytes of a `png` or `svg` icon stored as a `data:` URL, with the file
/// extension to save them under. Other types (webp, ico) have no portable
/// desktop-entry support, so they return `None` and the caller falls back to
/// DockPanda's own icon.
pub fn icon_file_bytes(data_url: &str) -> Option<(&'static str, Vec<u8>)> {
    let (extension, body) = if let Some(body) = data_url.strip_prefix("data:image/png;base64,") {
        ("png", body)
    } else {
        ("svg", data_url.strip_prefix("data:image/svg+xml;base64,")?)
    };
    decode_base64(body).map(|bytes| (extension, bytes))
}

fn decode_base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut buffer, mut bits) = (0u32, 0u32);
    for byte in text.trim_end_matches('=').bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        buffer = (buffer << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }
    (!out.is_empty()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_link_carries_the_shortcut_id() {
        let id = Uuid::parse_str("6f1c2d3e-4a5b-4c6d-8e7f-0a1b2c3d4e5f").unwrap();
        assert_eq!(
            shortcut_link(id),
            "dockpanda://open?shortcut=6f1c2d3e-4a5b-4c6d-8e7f-0a1b2c3d4e5f"
        );
        // And the deep-link parser reads it back.
        assert_eq!(
            crate::parse_open_link(&shortcut_link(id)).unwrap(),
            crate::OpenLink::Shortcut { id }
        );
    }

    #[test]
    fn file_names_are_safe_on_every_os() {
        assert_eq!(file_stem("Acme Mail"), "Acme Mail");
        assert_eq!(file_stem("a/b\\c:d*e?"), "a-b-c-d-e-");
        assert_eq!(file_stem("  ..hidden.. "), "hidden");
        assert_eq!(file_stem("CON"), "DockPanda app");
        assert_eq!(file_stem("   "), "DockPanda app");
        assert_eq!(file_stem("x\ny"), "x-y");
        assert_eq!(file_stem(&"é".repeat(100)).chars().count(), 60);
    }

    #[test]
    fn builds_a_windows_internet_shortcut() {
        let text = windows_url_file(
            "dockpanda://open?shortcut=abc",
            r"C:\Apps\DockPanda\dockpanda.exe",
        );
        assert_eq!(
            text,
            "[InternetShortcut]\r\nURL=dockpanda://open?shortcut=abc\r\nIconFile=C:\\Apps\\DockPanda\\dockpanda.exe\r\nIconIndex=0\r\n"
        );
    }

    #[test]
    fn builds_a_linux_desktop_entry_with_quoted_exec() {
        let text = linux_desktop_entry(
            "Acme Mail",
            "/opt/Dock Panda/dockpanda",
            "dockpanda://open?shortcut=abc",
            "/home/me/.local/share/dockpanda/icons/abc.png",
        );
        assert!(text.starts_with("[Desktop Entry]\nType=Application\n"));
        assert!(text.contains("Name=Acme Mail\n"));
        assert!(
            text.contains("Exec=\"/opt/Dock Panda/dockpanda\" \"dockpanda://open?shortcut=abc\"\n")
        );
        assert!(text.contains("Icon=/home/me/.local/share/dockpanda/icons/abc.png\n"));
        assert!(text.contains("Terminal=false\n"));
        // Escaping: quotes, dollars, backslashes and percent signs cannot break the Exec line.
        let tricky = linux_desktop_entry("N\nX", "/p/$x\"y%z", "l", "dockpanda");
        assert!(tricky.contains("Name=NX\n"));
        assert!(tricky.contains("Exec=\"/p/\\$x\\\"y%%z\" \"l\"\n"));
    }

    #[test]
    fn builds_a_macos_webloc() {
        let text = macos_webloc("dockpanda://open?shortcut=a&b");
        assert!(text.contains("<string>dockpanda://open?shortcut=a&amp;b</string>"));
        assert!(text.contains("<key>URL</key>"));
    }

    #[test]
    fn decodes_png_and_svg_icons_only() {
        let (ext, bytes) = icon_file_bytes("data:image/png;base64,iVBORw0KGgo=").unwrap();
        assert_eq!(
            (ext, bytes.as_slice()),
            ("png", &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a][..])
        );
        let (ext, bytes) = icon_file_bytes("data:image/svg+xml;base64,PHN2Zz48L3N2Zz4=").unwrap();
        assert_eq!((ext, bytes.as_slice()), ("svg", &b"<svg></svg>"[..]));
        assert!(icon_file_bytes("data:image/webp;base64,AAAA").is_none());
        assert!(icon_file_bytes("data:image/png;base64,@@@@").is_none());
        assert!(icon_file_bytes("data:image/png;base64,").is_none());
    }
}
