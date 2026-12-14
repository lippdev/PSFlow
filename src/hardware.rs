use super::quality::{self, Field};

#[repr(C)]
pub struct Hardware {
    pub fg: u32,
    pub sr: u32,
    pub nr: u32,
    reflex: u32,
    anti_lag: u32,
    hdr: u32,
    optical_flow: u32,
    fsr_aa: u32,
    fsr_provider: [u8; 96],
}

unsafe extern "C" {
    fn portal_capabilities(out: *mut Hardware);
}

impl Hardware {
    pub fn detect() -> Self {
        let mut caps = Self {
            fg: 0,
            sr: 0,
            nr: 0,
            reflex: 0,
            anti_lag: 0,
            hdr: 0,
            optical_flow: 0,
            fsr_aa: 0,
            fsr_provider: [0; 96],
        };
        unsafe { portal_capabilities(&mut caps) };
        caps
    }

    pub fn has_hdr(&self) -> bool {
        self.hdr != 0
    }

    pub fn fsr_name(&self) -> String {
        let bytes = self
            .fsr_provider
            .split(|&b| b == 0)
            .next()
            .unwrap_or_default();
        match std::str::from_utf8(bytes) {
            Ok(name) if !name.is_empty() && name != "unknown" => format!("FSR {name}"),
            _ => "FSR".into(),
        }
    }

    pub fn choices(&self, path: &str) -> u32 {
        match path {
            "frameGenerationBackend" => self.fg,
            "nrRuntime" => self.nr,
            "videoSrQuality" | "dualSrQuality" => self.sr,
            "antiAlias.method" => 7 | ((self.sr & 1) << 3) | (self.fsr_aa << 4),
            "fgMotion" | "nrMotion" | "srMotion" if self.optical_flow == 0 => 5,
            _ => u32::MAX,
        }
    }

    pub fn visible(&self, f: &Field) -> bool {
        match f.path {
            "amdAntiLag" => self.anti_lag != 0,
            "nvidiaReflex" => self.reflex != 0,
            "dlssSrModel" => self.sr & 1 != 0,
            _ if matches!(f.group, "DLSS NR" | "NR protection")
                || f.group.starts_with("NR layer ") =>
            {
                self.nr != 0
            }
            _ if f.group == "HDR" => self.hdr != 0,
            _ if f.group == "Super resolution" => self.sr != 0,
            _ if f.group == "Frame Generation" => self.fg != 0,
            _ => true,
        }
    }

    pub fn first_fg(&self, external: bool) -> Option<u32> {
        let mask = self.fg & if external { 0xe00 } else { 0xff };
        if mask & (1 << 4) != 0 {
            Some(4)
        } else {
            (mask != 0).then(|| mask.trailing_zeros())
        }
    }

    pub fn normalize(&self, fields: &[Field], values: &mut [f32]) {
        let mut replaced_generator = false;
        for (field, value) in fields.iter().zip(values.iter_mut()) {
            let mask = self.choices(field.path);
            if mask != u32::MAX && mask & 1u32.checked_shl(*value as u32).unwrap_or(0) == 0 {
                *value = if field.path == "frameGenerationBackend" {
                    replaced_generator = true;
                    self.first_fg(false)
                        .or_else(|| self.first_fg(true))
                        .map_or(field.initial, |v| v as f32)
                } else if mask == 0 {
                    field.initial
                } else {
                    mask.trailing_zeros() as f32
                };
            }
            match field.path {
                "nr" | "sr" | "protection.enabled" | "nvidiaReflex" | "amdAntiLag"
                | "videoHdr.enabled"
                    if !self.visible(field) =>
                {
                    *value = 0.
                }
                "dualSrEnabled" if self.sr == 0 => *value = 0.,
                _ => {}
            }
        }
        if replaced_generator {
            // A saved multiplier belongs to the selected engine, not its fallback.
            let multiplier = fields.iter().position(|f| f.path == "multiplier").unwrap();
            values[multiplier] = fields[multiplier].initial;
        }
        quality::normalize(fields, values);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Hardware {
        Hardware {
            fg: 1 << 2,
            sr: 1 << 5,
            nr: 0,
            reflex: 0,
            anti_lag: 1,
            hdr: 0,
            optical_flow: 1,
            fsr_aa: 1,
            fsr_provider: [0; 96],
        }
    }

    #[test]
    fn missing_generator_does_not_start_a_different_engine() {
        let caps = fixture();
        let fields = quality::schema();
        let index = |path| fields.iter().position(|f| f.path == path).unwrap();
        for (saved, expected_multiplier) in [(8., 1.), (9., 1.), (4., 1.), (2., 2.)] {
            let mut values: Vec<_> = fields.iter().map(|field| field.initial).collect();
            values[index("frameGenerationBackend")] = saved;
            values[index("multiplier")] = 2.;
            caps.normalize(&fields, &mut values);
            assert_eq!(values[index("frameGenerationBackend")], 2.);
            assert_eq!(values[index("multiplier")], expected_multiplier);
        }
    }

    #[test]
    fn radeon_restores_only_supported_settings_from_an_rtx_profile() {
        let caps = fixture();
        let fields = quality::schema();
        let i = |path| fields.iter().position(|f| f.path == path).unwrap();
        let mut values: Vec<_> = fields.iter().map(|f| f.initial).collect();
        for path in ["nr", "sr", "nvidiaReflex", "videoHdr.enabled", "amdAntiLag"] {
            values[i(path)] = 1.;
        }
        caps.normalize(&fields, &mut values);
        for path in ["nr", "nvidiaReflex", "videoHdr.enabled", "nrRuntime"] {
            assert!(!caps.visible(&fields[i(path)]));
        }
        assert_eq!(
            [
                values[i("nr")],
                values[i("nvidiaReflex")],
                values[i("videoHdr.enabled")]
            ],
            [0.; 3]
        );
        assert_eq!([values[i("sr")], values[i("amdAntiLag")]], [1.; 2]);
        assert_eq!(
            [values[i("videoSrQuality")], values[i("dualSrQuality")]],
            [5.; 2]
        );
        assert_eq!(values[i("frameGenerationBackend")], 2.);
        assert_eq!(caps.choices("antiAlias.method"), 0b10111);
        assert!(caps.first_fg(true).is_none());
    }

    #[test]
    fn saved_dlaa_survives_normalization_only_with_dlss_support() {
        let fields = quality::schema();
        let method = fields
            .iter()
            .position(|f| f.path == "antiAlias.method")
            .unwrap();
        for fsr_aa in [0, 1] {
            for (dlss, expected) in [(0, 0.), (1, 3.)] {
                let mut caps = fixture();
                caps.sr |= dlss;
                caps.fsr_aa = fsr_aa;
                let mut values: Vec<_> = fields.iter().map(|f| f.initial).collect();
                values[method] = 3.;
                caps.normalize(&fields, &mut values);
                assert_eq!(values[method], expected);
            }
        }
    }

    #[test]
    fn rtx_can_offer_fsr_alongside_native_features() {
        let mut caps = fixture();
        caps.sr |= 1;
        caps.nr = 1 << 2;
        caps.fg |= 1 << 4 | 1 << 9;
        caps.reflex = 1;
        caps.anti_lag = 0;
        let fields = quality::schema();
        let visible = |path| caps.visible(fields.iter().find(|f| f.path == path).unwrap());
        assert!(visible("nr") && visible("nvidiaReflex") && !visible("amdAntiLag"));
        assert_eq!(caps.first_fg(false), Some(4));
        assert_eq!(caps.first_fg(true), Some(9));
        assert_eq!(caps.choices("antiAlias.method"), 31);
        caps.fsr_provider[..5].copy_from_slice(b"3.1.5");
        assert_eq!(caps.fsr_name(), "FSR 3.1.5");
        caps.fsr_aa = 0;
        assert_eq!(caps.choices("antiAlias.method"), 15);
    }
}
