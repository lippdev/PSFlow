use base64::{Engine as _, engine::general_purpose::STANDARD};
use std::{
    ffi::{CString, c_char, c_void},
    time::{Duration, Instant},
};
unsafe extern "C" {
    fn portal_pair_start(host: *const c_char, account: *const u8, pin: u32) -> *mut c_void;
    fn portal_pair_status(registration: *mut c_void) -> i32;
    fn portal_pair_finish(registration: *mut c_void, profile: *const u16) -> bool;
}
pub fn account_id(value: &str) -> Option<[u8; 8]> {
    let value = value.trim();
    if value.bytes().all(|b| b.is_ascii_digit()) {
        return value.parse::<u64>().ok().map(u64::to_le_bytes);
    }
    // An eight-byte Chiaki ID always ends in '=' and can start with '0x'.
    if value.ends_with('=') {
        return STANDARD.decode(value).ok()?.try_into().ok();
    }
    let hex = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
        .or_else(|| (value.len() == 16).then_some(value))?;
    if hex.len() > 16 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u64::from_str_radix(hex, 16).ok().map(u64::to_le_bytes)
}
pub fn valid_pin(pin: &str) -> bool {
    pin.len() == 8 && pin.bytes().all(|b| b.is_ascii_digit())
}
pub fn register(file: &[u16], host: &str, account: [u8; 8], pin: &str) -> i32 {
    let Ok(host) = CString::new(host.trim()) else {
        return -1;
    };
    if !valid_pin(pin) {
        return -1;
    }
    let registration =
        unsafe { portal_pair_start(host.as_ptr(), account.as_ptr(), pin.parse().unwrap()) };
    if registration.is_null() {
        return -2;
    }
    let started = Instant::now();
    let status = loop {
        let state = unsafe { portal_pair_status(registration) };
        if state != 0 {
            break state;
        }
        if started.elapsed() >= Duration::from_secs(30) {
            break -3;
        }
        std::thread::sleep(Duration::from_millis(40));
    };
    let saved = unsafe {
        portal_pair_finish(
            registration,
            if status == 1 {
                file.as_ptr()
            } else {
                std::ptr::null()
            },
        )
    };
    if saved {
        0
    } else if status == 1 {
        -4
    } else {
        status
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn account_formats_match() {
        assert_eq!(account_id("1"), account_id("AQAAAAAAAAA="));
        assert_eq!(account_id("x"), None);
    }

    #[test]
    fn local_account_formats_match_chiaki_bytes() {
        let expected = Some([0xef, 0xcd, 0xab, 0x89, 0x67, 0x45, 0x23, 0x01]);
        for id in [
            "81985529216486895",
            "782riWdFIwE=",
            "0x0123456789ABCDEF",
            " 0X123456789abcdef ",
            "0123456789abcdef",
        ] {
            assert_eq!(account_id(id), expected, "{id}");
        }
        assert_eq!(account_id("0xffffffffffffffff"), Some([255; 8]));
    }

    #[test]
    fn digit_only_ids_stay_decimal_unless_prefixed() {
        assert_eq!(account_id("0000000000000010"), Some(10u64.to_le_bytes()));
        assert_eq!(account_id("0x0000000000000010"), Some(16u64.to_le_bytes()));
        // A valid padded Base64 ID can also begin with the hex prefix.
        assert_eq!(
            account_id("0xAAAAAAAAA="),
            Some([0xd3, 0x10, 0, 0, 0, 0, 0, 0])
        );
    }

    #[test]
    fn invalid_or_oversized_ids_are_rejected() {
        for id in [
            "",
            "0x",
            "0x+1",
            "0xZZ",
            "0x00000000000000000",
            "18446744073709551616",
            "abcd",
            "AQAAAA==",
            "AAAAAAAAAAAA",
        ] {
            assert_eq!(account_id(id), None, "{id}");
        }
    }
}
