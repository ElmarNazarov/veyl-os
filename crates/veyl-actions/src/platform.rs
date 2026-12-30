//! What is missing on computers without an x86 processor, such as a Mac.
//! Every difference between processors in this crate is decided here.

use crate::{ActionError, Result};
use veyl_proto::ErrorCode;

/// The processor this program was built for, in the spelling of Flathub.
pub const ARCH: &str = std::env::consts::ARCH;

const X86: &str = "x86_64";
const STEAM: &str = "com.valvesoftware.Steam";

/// Windows programs are made for x86, and Wine does not translate them.
pub fn check_windows(arch: &str) -> Result<()> {
    if arch == X86 {
        return Ok(());
    }
    Err(ActionError::new(
        ErrorCode::Unsupported,
        format!(
            "Windows programs do not run on this computer yet: they are made for \
             x86 processors, and this one is {arch}"
        ),
    ))
}

/// Flathub offers no build of a program for this processor.
pub fn not_on_flathub(arch: &str, app_id: &str) -> ActionError {
    if arch == X86 {
        return ActionError::not_found(format!("{app_id} is not on Flathub"));
    }
    let mut message = format!(
        "{app_id} is not on Flathub for this computer's processor ({arch}); \
         many programs exist only for x86"
    );
    if app_id == STEAM {
        message.push_str(
            ". On a Mac, Steam comes from Asahi Linux: run \"sudo dnf install steam\" in a \
             terminal. Most games need 16 GB of memory",
        );
    }
    ActionError::new(ErrorCode::Unsupported, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mac_is_told_what_is_missing() {
        assert!(check_windows("x86_64").is_ok());
        let error = check_windows("aarch64").unwrap_err();
        assert_eq!(error.code, ErrorCode::Unsupported);

        let error = not_on_flathub("x86_64", "org.example.App");
        assert_eq!(error.message, "org.example.App is not on Flathub");
        let error = not_on_flathub("aarch64", STEAM);
        assert_eq!(error.code, ErrorCode::Unsupported);
        assert!(error.message.contains("dnf install steam"));
    }
}
