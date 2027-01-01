#[derive(Clone, Copy, PartialEq)]
pub(super) enum PairStep {
    Search,
    Address,
    Credentials,
    Complete,
}

impl PairStep {
    pub(super) fn fields(self) -> &'static [usize] {
        match self {
            Self::Address => &[0],
            Self::Credentials => &[2, 1],
            _ => &[],
        }
    }
}

pub(super) fn valid_address(host: &str) -> bool {
    let host = host.trim();
    if host.is_empty() || !host.bytes().all(|b| b.is_ascii_graphic()) {
        return false;
    }
    if host.contains('.') && host.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return host.parse::<std::net::Ipv4Addr>().is_ok();
    }
    true
}

pub(super) fn pasted_credential(field: &str, text: &str, pin: bool) -> Option<String> {
    let text = text.trim();
    if text.is_empty() || field.len() + text.len() > 32 {
        return None;
    }
    let mut value = format!("{field}{text}");
    if pin {
        if value.len() == 9 && value.as_bytes()[4] == b' ' {
            value.remove(4);
        }
        crate::pairing::valid_pin(&value).then_some(value)
    } else {
        crate::pairing::account_id(&value).map(|_| value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pin_paste_rejects_invalid_or_excess_input() {
        for text in ["123456789", "12a345678", "1234\n5678", "1234567", " "] {
            assert_eq!(pasted_credential("", text, true), None, "{text:?}");
        }
        assert_eq!(pasted_credential("0", "12345678", true), None);
    }

    #[test]
    fn id_paste_never_filters_or_truncates() {
        for text in [
            "0x1\n2",
            "0xA\u{200b}B",
            "0xZZ",
            "AQAAAA==",
            "18446744073709551616",
            "000000000000000000000000000000001",
        ] {
            assert_eq!(pasted_credential("", text, false), None, "{text:?}");
        }
    }

    #[test]
    fn paste_preserves_credentials_and_appends_to_existing_input() {
        assert_eq!(
            pasted_credential("", " 0123 4567\r\n", true).as_deref(),
            Some("01234567")
        );
        assert_eq!(
            pasted_credential("0123", "4567", true).as_deref(),
            Some("01234567")
        );
        for id in [
            "AQAAAAAAAAA=",
            "0xAAAAAAAAA=",
            "0xAb",
            "0012",
            "18446744073709551615",
        ] {
            let text = format!(" {id}\r\n");
            assert_eq!(pasted_credential("", &text, false).as_deref(), Some(id));
        }
    }

    #[test]
    fn pairing_only_accepts_input_for_the_current_step() {
        assert!(PairStep::Search.fields().is_empty());
        assert_eq!(PairStep::Address.fields(), &[0]);
        assert_eq!(PairStep::Credentials.fields(), &[2, 1]);
        assert!(PairStep::Complete.fields().is_empty());
    }

    #[test]
    fn manual_address_keeps_supported_host_formats() {
        assert!(!valid_address(""));
        assert!(!valid_address("   "));
        assert!(!valid_address("ps 5"));
        assert!(!valid_address("192.168.1.256"));
        assert!(!valid_address("192.168.1"));
        assert!(valid_address("192.168.1.20"));
        assert!(valid_address("ps5.local"));
        assert!(valid_address("fe80::1"));
    }
}
