//! Files that look like programs but cannot be installed here: Mac programs, packages of
//! other Linux systems and AppImages. `veylctl open` explains them and offers Flathub.

use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Foreign {
    /// .dmg or .pkg: made for macOS.
    Mac,
    /// .deb or .rpm: Veyl cannot change its system files.
    Package,
    /// .AppImage: runs without checks or a sandbox.
    AppImage,
}

pub fn kind_of(path: &Path) -> Option<Foreign> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    match extension.as_str() {
        "dmg" | "pkg" => Some(Foreign::Mac),
        "deb" | "rpm" => Some(Foreign::Package),
        "appimage" => Some(Foreign::AppImage),
        _ => None,
    }
}

/// The program's name in a file name such as `Bitwarden-Connector-2026.11.0-arm64.dmg`.
pub fn guess_name(path: &Path) -> String {
    const NOISE: [&str; 24] = [
        "aarch64",
        "amd64",
        "arm64",
        "darwin",
        "deb",
        "el9",
        "fc",
        "i386",
        "i686",
        "installer",
        "linux",
        "mac",
        "macos",
        "noarch",
        "osx",
        "portable",
        "release",
        "rpm",
        "setup",
        "stable",
        "universal",
        "x64",
        "x86",
        "x86_64",
    ];
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let words: Vec<&str> = stem
        .split(['-', '_', '.', ' ', '+'])
        .filter(|word| !word.is_empty() && !word.contains(|c: char| c.is_ascii_digit()))
        .filter(|word| !NOISE.contains(&word.to_ascii_lowercase().as_str()))
        .take(3)
        .collect();
    words.join(" ")
}

/// A title and a sentence, in English or Russian.
pub fn explain(kind: Foreign, russian: bool) -> (&'static str, &'static str) {
    match (kind, russian) {
        (Foreign::Mac, false) => (
            "This is a program for Mac",
            "Mac programs do not run on Linux. Veyl looks for the same program on Flathub.",
        ),
        (Foreign::Mac, true) => (
            "Это программа для Mac",
            "Программы для Mac не работают в Linux. Veyl поищет такую же программу во Flathub.",
        ),
        (Foreign::Package, false) => (
            "This package is for another Linux system",
            "Veyl does not change its system files, so .deb and .rpm packages are not installed. \
             Veyl looks for the same program on Flathub.",
        ),
        (Foreign::Package, true) => (
            "Этот пакет для другой системы Linux",
            "Veyl не меняет свои системные файлы, поэтому пакеты .deb и .rpm не ставятся. \
             Veyl поищет такую же программу во Flathub.",
        ),
        (Foreign::AppImage, false) => (
            "AppImage programs are not started",
            "They run without checks and without a sandbox. Veyl looks for the same program \
             on Flathub.",
        ),
        (Foreign::AppImage, true) => (
            "Программы AppImage не запускаются",
            "Они работают без проверки и без песочницы. Veyl поищет такую же программу во Flathub.",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_and_names() {
        let kind = |name: &str| kind_of(Path::new(name));
        assert_eq!(kind("/a/Bitwarden.DMG"), Some(Foreign::Mac));
        assert_eq!(kind("a.pkg"), Some(Foreign::Mac));
        assert_eq!(kind("a.deb"), Some(Foreign::Package));
        assert_eq!(kind("a.rpm"), Some(Foreign::Package));
        assert_eq!(kind("Obsidian-1.5.AppImage"), Some(Foreign::AppImage));
        assert_eq!(kind("setup.exe"), None);
        assert_eq!(kind("dmg"), None);

        let name = |file: &str| guess_name(Path::new(file));
        assert_eq!(
            name("/home/u/Bitwarden-Connector-2026.11.0-arm64.dmg"),
            "Bitwarden Connector"
        );
        assert_eq!(
            name("telegram-desktop_4.14.9-1_amd64.deb"),
            "telegram desktop"
        );
        assert_eq!(name("Obsidian-1.5.12.AppImage"), "Obsidian");
        assert_eq!(name("1.2.3.dmg"), "");
    }
}
