#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Control {
    Resolution,
    Codec,
    Range,
}

impl Control {
    pub fn choices(self) -> [&'static str; 2] {
        match self {
            Self::Resolution => ["720p", "1080p"],
            Self::Codec => ["H.265", "H.264"],
            Self::Range => ["SDR", "HDR"],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StreamVideo {
    pub height: u32,
    // Values match Remote Play's H264, H265 and H265Hdr.
    pub codec: u32,
}

impl StreamVideo {
    pub fn defaults() -> Self {
        let avc = std::env::var("PSFLOW_VIDEO_CODEC").is_ok_and(|s| s.eq_ignore_ascii_case("h264"));
        Self {
            height: 1080,
            codec: u32::from(!avc),
        }
    }

    pub fn load(&mut self, saved: &serde_json::Map<String, serde_json::Value>) {
        if saved.get("stream.height").and_then(|n| n.as_f64()) == Some(720.) {
            self.height = 720;
        }
        if let Some(value) = saved.get("stream.codec").and_then(|n| n.as_f64())
            && [0., 1., 2.].contains(&value)
        {
            self.codec = value as u32;
        }
    }

    pub fn entries(self) -> [(&'static str, f32); 2] {
        [
            ("stream.height", self.height as f32),
            ("stream.codec", self.codec as f32),
        ]
    }

    pub fn selected(self, control: Control) -> usize {
        match control {
            Control::Resolution => usize::from(self.height == 1080),
            Control::Codec => usize::from(self.codec == 0),
            Control::Range => usize::from(self.codec == 2),
        }
    }

    pub fn choose(mut self, control: Control, option: usize) -> Self {
        match (control, option) {
            (Control::Resolution, 0) => self.height = 720,
            (Control::Resolution, 1) => self.height = 1080,
            (Control::Codec, 0) => self.codec = self.codec.max(1),
            (Control::Codec, 1) => self.codec = 0,
            (Control::Range, 0 | 1) if self.codec != 0 => self.codec = 1 + option as u32,
            _ => (),
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn switching_to_avc_clears_hdr_and_the_saved_profile_round_trips() {
        let initial = StreamVideo {
            height: 1080,
            codec: 1,
        };
        let hdr = initial
            .choose(Control::Resolution, 0)
            .choose(Control::Range, 1);
        assert_eq!((hdr.height, hdr.codec), (720, 2));
        let json = hdr
            .entries()
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v.into()))
            .collect();
        let mut loaded = initial;
        loaded.load(&json);
        assert_eq!(loaded, hdr);
        let avc = hdr.choose(Control::Codec, 1).choose(Control::Range, 1);
        assert_eq!(avc.codec, 0);
        assert_eq!(avc.choose(Control::Codec, 0).codec, 1);
    }
}
