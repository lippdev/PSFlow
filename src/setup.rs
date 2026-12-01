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

#[cfg(test)]
mod tests {
    use super::*;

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
