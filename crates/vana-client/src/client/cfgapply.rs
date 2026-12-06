//! What the config ids do in the world, run on every change and once at login (registering a callback calls
//! it with the current value, FUN_1018e110). Ids read where they are used (camera, keys, filters, colours)
//! need nothing here.

use super::World;
use crate::gamecfg::{TABLE, Values};

/// All ids, as at login.
pub fn apply_all(w: &mut World) {
    normalise(&mut w.game);
    for d in TABLE {
        apply(w, d.id);
    }
}

/// Window 2's -1 width and resize time follow window 1 (callbacks of 0xc5 / 0xc6).
pub fn normalise(v: &mut Values) {
    for (w2, w1) in [(0xc5, 0x9c), (0xc6, 0x11)] {
        if v.get_i(w2) == -1 {
            v.set(w2, v.get(w1));
        }
    }
}

pub fn apply(w: &mut World, id: u16) {
    match id {
        // LAB_101a2c60: *(DAT_10565d34 + 0x51) = (v == 0).
        7 => w.auto_lock = w.game.get(7) == 0,
        // Log window 1's setters (FUN_10162e60 and its siblings, the width's case runs the line setters first): each
        // opens it at the max (FUN_10162ef0), which is why the log comes up full at login.
        0x0e | 0x0f | 0x10 | 0x11 | 0x9c => {
            w.log.cfg = super::logwin::LogCfg::from_config(&w.game);
            w.log.fill();
            let cfg = w.log.cfg;
            w.modern_log.anim.fill(&cfg);
        }
        // Window 2's (LAB_101aaa90): 0xb4 opens or closes it (window 1 reopens through its mask), every setter fills it.
        0xb4 | 0xb6 | 0xb7 | 0xb8 | 0xc5 | 0xc6 => {
            w.log2.cfg = super::logwin::LogCfg::for_window(&w.game, true);
            w.log2.fill();
        }
        // The masks (LAB_1019a220): the window reopens (its lines through the new mask) at the max.
        0xb9 | 0xba => w.log.fill(),
        0xbb | 0xbc => w.log2.fill(),
        // SE / music level (FUN_10035060 / FUN_10036480): the app sets the mixer.
        9 | 10 => w.volume_dirty = true,
        // Misc. 4 chat filter (LAB_1019bf20 -> FUN_1019bec0): the lists load when it turns on.
        0xce => super::spamfilter::apply(w),
        _ => {}
    }
}

/// The chat filters the server keeps (LAB_101aa980, the setter of 0x32 / 0x33 / 0x35): 0x32 / 0x33 are SAVE_CONF's
/// words @4 / @8, 0x35 byte 1 bits 3..4; a change goes out at once as c2s 0x0DB kind 0 (FUN_100e4610) with the party
/// languages. Run for the ids a step changed, not at load (kind 5 ids are not saved).
pub fn server_conf(w: &mut World, id: u16) {
    let v = w.game.get(id);
    match id {
        0x32 => w.conf_sys[4..8].copy_from_slice(&v.to_le_bytes()),
        0x33 => w.conf_sys[8..12].copy_from_slice(&v.to_le_bytes()),
        0x35 => w.conf_sys[1] = w.conf_sys[1] & !0x18 | (v as u8) << 3 & 0x18,
        _ => return,
    }
    super::partymenu::send_0db(w, 0, w.game.get(0x98));
}

/// s2c 0x0B4 (FUN_101aaa50 after the session's copy, LAB_100e4f20): the server's words set 0x32, 0x33 and 0x35, and
/// each one that changed runs its setter, so the first one after login is echoed (LSB counts on that).
pub fn from_server(w: &mut World, c: [u8; 12]) {
    w.conf_sys = c;
    let word = |i: usize| u32::from_le_bytes(c[i..i + 4].try_into().unwrap());
    for (id, v) in [(0x32, word(4)), (0x33, word(8)), (0x35, (c[1] >> 3 & 3) as u32)] {
        if w.game.set(id, v) {
            apply(w, id);
            server_conf(w, id);
        }
    }
}

/// Config 0x49 focal length for the field of view.
pub fn focal(v: &Values) -> f32 {
    v.get_i(0x49).clamp(242, 902) as f32
}

/// A chat line's colour by its kind (s2c 0x017 / our sends): say 0x1b, shout 0x1c, tell 0x1d, party 0x1e,
/// linkshell 0x1f, emote 0x20, yell 0x9b, linkshell 2 0xb3, unity 0xb0.
pub fn chat_colour(v: &Values, kind: u8) -> [u8; 4] {
    let id = match kind {
        1 => 0x1c,
        3 => 0x1d,
        4 => 0x1e,
        5 => 0x1f,
        7 | 8 => 0x20,
        0x1a => 0x9b,
        0x1b => 0xb3,
        0x21 => 0xb0,
        _ => 0x1b,
    };
    crate::dat::battle::argb_bytes(v.get(id))
}

/// The local time (hour, minute, second).
pub fn local_hms() -> [u8; 3] {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
        + utc_offset();
    [(secs / 3600).rem_euclid(24) as u8, (secs / 60).rem_euclid(60) as u8, secs.rem_euclid(60) as u8]
}

/// A timestamp (0xb5: 1 hh:mm, 2 hh:mm:ss; English is 12-hour, FUN_101bf740) with its space; empty for 0.
pub fn stamp_text(mode: u32, [h, m, s]: [u8; 3]) -> String {
    let h12 = if h % 12 == 0 { 12 } else { h % 12 };
    match mode {
        1 => format!("[{h12:02}:{m:02}] "),
        2 => format!("[{h12:02}:{m:02}:{s:02}] "),
        _ => String::new(),
    }
}

/// The local UTC offset in seconds, from date(1) once.
fn utc_offset() -> i64 {
    static OFF: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    *OFF.get_or_init(|| {
        // Windows: UTC = local + bias (minutes), the daylight or standard bias added while it applies.
        #[cfg(windows)]
        {
            use windows_sys::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
            let mut tz: TIME_ZONE_INFORMATION = unsafe { std::mem::zeroed() };
            let id = unsafe { GetTimeZoneInformation(&mut tz) };
            let extra = match id {
                1 => tz.StandardBias,
                2 => tz.DaylightBias,
                _ => 0,
            };
            return -((tz.Bias + extra) as i64) * 60;
        }
        // iOS (not retail): no `date` to run there.
        #[cfg(target_os = "ios")]
        return crate::ios::system::utc_offset();
        #[allow(unreachable_code)]
        let out = std::process::Command::new("date").arg("+%z").output().ok();
        let s = out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        let (sign, digits) = match s.strip_prefix('-') {
            Some(d) => (-1, d),
            None => (1, s.strip_prefix('+').unwrap_or(&s)),
        };
        let n: i64 = digits.parse().unwrap_or(0);
        sign * ((n / 100) * 3600 + (n % 100) * 60)
    })
}

/// The projection aspect: the window's, or with `retail` the chosen ratio (0x43 in game, 0xab in the lobby)
/// as FUN_100147a0 builds it: 1 / ((h / (0.75 w)) * 0.791).
pub fn aspect(window: [u32; 2], retail: bool, ratio: u32) -> f32 {
    if !retail {
        return window[0] as f32 / window[1].max(1) as f32;
    }
    let r = super::configui::ASPECTS.get(ratio as usize).map_or(4.0 / 3.0, |a| a.1);
    0.75 * r / 0.791
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_aspect() {
        let v = Values::default();
        assert_eq!(focal(&v), 350.0);
        assert_eq!(chat_colour(&v, 3), [0xa0, 0x40, 0xa0, 0x80]);
        assert_eq!(v.get(0xb5), 0);
        // 12-hour (FUN_101bf740): 00:05 is 12:05, 13:07:09 is 01:07:09.
        assert_eq!(
            (stamp_text(0, [0, 5, 0]), stamp_text(1, [0, 5, 0]), stamp_text(2, [13, 7, 9])),
            (String::new(), "[12:05] ".into(), "[01:07:09] ".into())
        );
        assert!((aspect([1600, 900], false, 0) - 16.0 / 9.0).abs() < 1e-6);
        assert!((aspect([1600, 900], true, 0) - 1.0 / 0.791).abs() < 1e-5);
    }
}
