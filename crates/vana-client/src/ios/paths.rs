//! Paths on iOS. The app's container moves (its path holds an id the system may change on a reinstall or a
//! restore), and a config copied from the Mac names the Mac's folders, so no saved absolute path is trusted.

use crate::config::Config;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_foundation::NSString;
use std::path::Path;

/// The game folder is always the container's own (`Library/Application Support/vana-client/game`, where the
/// Mac's copy lands), and no server has a folder of its own.
pub fn fix(cfg: &mut Config) {
    cfg.game_dir = crate::config::data_dir().join("game");
    cfg.server_game_dirs.clear();
    // The lobby's version is the game files'. `Config::load` looked for it before the folder was set right, and the
    // files here are the Mac's, whose version the copy writes in its marker (`tools/ios_sync.py`): without it a
    // new device offered the built-in version and a retail login was refused (FFXI-3331, 2026-12-06).
    cfg.follow_applied_version();
    let copied = std::fs::read_to_string(cfg.game_dir.join(".vana-copied")).unwrap_or_default();
    let copied = copied.trim();
    if crate::patch::version_key(copied) > crate::patch::version_key(&cfg.client_version) {
        log::info!("client version {} -> {copied} (the game files copied from the Mac)", cfg.client_version);
        cfg.client_version = copied.to_string();
    }
    exclude_from_backup(&cfg.game_dir);
}

/// Keeps a folder out of the device's backups: the game files are 14 GB that the Mac has anyway. The mark is the
/// folder's own, so it is set again each start (a copy from the Mac may have made the folder anew).
fn exclude_from_backup(dir: &Path) {
    if !dir.is_dir() {
        return;
    }
    let Some(path) = dir.to_str() else { return };
    // SAFETY: Foundation calls with live objects; the key is NSURLIsExcludedFromBackupKey's own string, and the
    // error is not asked for.
    let ok: bool = unsafe {
        let url: Retained<AnyObject> = msg_send![class!(NSURL), fileURLWithPath: &*NSString::from_str(path)];
        let yes: Retained<AnyObject> = msg_send![class!(NSNumber), numberWithBool: true];
        msg_send![
            &*url,
            setResourceValue: &*yes,
            forKey: &*NSString::from_str("NSURLIsExcludedFromBackupKey"),
            error: std::ptr::null_mut::<*mut AnyObject>(),
        ]
    };
    if !ok {
        log::warn!("{}: not marked as left out of backups", dir.display());
    }
}
