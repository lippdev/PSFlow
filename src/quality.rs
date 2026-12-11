#[derive(Clone)]
pub struct Field {
    pub group: &'static str,
    pub label: &'static str,
    pub path: &'static str,
    pub min: f32,
    pub max: f32,
    pub initial: f32,
    pub step: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResetScope {
    Filters,
    Dlss,
    FrameGen,
    All,
}

impl ResetScope {
    pub fn contains(self, field: &Field) -> bool {
        let group = if field.group == "Frame Generation" {
            Self::FrameGen
        } else if field.group == "DLSS NR" || field.group.starts_with("NR layer ") {
            Self::Dlss
        } else {
            Self::Filters
        };
        self == Self::All || self == group
    }

    pub fn defaults(self, fields: &[Field], current: &[f32]) -> Vec<f32> {
        fields
            .iter()
            .zip(current)
            .map(|(f, &value)| if self.contains(f) { f.initial } else { value })
            .collect()
    }
}
pub fn schema() -> Vec<Field> {
    let mut fields: Vec<_> = include_str!("../quality.def")
        .lines()
        .map(|line| {
            let line = line
                .strip_prefix("FIELD(\"")
                .unwrap()
                .strip_suffix(')')
                .unwrap();
            let (group, tail) = line.split_once("\", \"").unwrap();
            let (label, tail) = tail.split_once("\", ").unwrap();
            let mut parts = tail.split(", ");
            let path = parts.next().unwrap();
            let mut num = || parts.next().unwrap().parse::<f32>().unwrap();
            Field {
                group,
                label,
                path,
                min: num(),
                max: num(),
                initial: num(),
                step: num(),
            }
        })
        .collect();
    for (path, label) in [
        ("nextBoostHud", "HUD protection"),
        ("nextBoostLowDelay", "Queue · lower latency"),
    ] {
        fields.push(Field {
            group: "Frame Generation",
            label,
            path,
            min: 0.,
            max: 1.,
            initial: 0.,
            step: 1.,
        });
    }
    fields
}

pub fn native_values(values: &[f32]) -> &[f32] {
    &values[..include_str!("../quality.def").lines().count()]
}
pub fn fg_limit(backend: u32) -> u32 {
    match backend {
        1 => 4,
        2 | 3 | 6 => 2,
        4 => 8,
        7 => 3,
        _ => 6,
    }
}

pub fn aa_quality_limit(method: u32) -> u32 {
    match method {
        0 => 2,
        1 => 3,
        _ => 0,
    }
}

pub fn normalize(fields: &[Field], values: &mut [f32]) {
    let index = |path| fields.iter().position(|field| field.path == path).unwrap();
    let backend_index = index("frameGenerationBackend");
    let backend = values[backend_index] as u32;
    let multiplier = index("multiplier");
    if backend == 8 {
        values[backend_index] = fields[backend_index].initial;
        values[multiplier] = fields[multiplier].initial;
    }
    values[multiplier] = values[multiplier].min(fg_limit(backend) as f32);
    let aa_method = values[index("antiAlias.method")] as u32;
    if aa_method != 1 {
        values[index("antiAlias.temporal")] = 0.;
    }
    let aa_quality = index("antiAlias.quality");
    values[aa_quality] = values[aa_quality].min(aa_quality_limit(aa_method) as f32);
}

#[cfg(test)]
mod tests {
    use super::{ResetScope, schema};

    #[test]
    fn resets_partition_the_schema_and_use_rust_defaults() {
        let fields = schema();
        let edited: Vec<_> = fields
            .iter()
            .map(|f| if f.initial == f.max { f.min } else { f.max })
            .collect();
        let scopes = [ResetScope::Filters, ResetScope::Dlss, ResetScope::FrameGen];
        for f in &fields {
            assert_eq!(scopes.iter().filter(|scope| scope.contains(f)).count(), 1);
        }
        for (scope, expected) in scopes.into_iter().zip([85, 124, 14]) {
            let values = scope.defaults(&fields, &edited);
            assert_eq!(
                values.iter().zip(&edited).filter(|(a, b)| a != b).count(),
                expected
            );
            for (i, f) in fields.iter().enumerate() {
                assert_eq!(
                    values[i],
                    if scope.contains(f) {
                        f.initial
                    } else {
                        edited[i]
                    },
                    "{}",
                    f.path
                );
            }
        }
        let defaults = ResetScope::All.defaults(&fields, &edited);
        assert_eq!(
            defaults,
            fields.iter().map(|f| f.initial).collect::<Vec<_>>()
        );
        for (path, expected) in [
            ("multiplier", 1.),
            ("frameGenerationBackend", 4.),
            ("finalFpsOnly", 0.),
            ("nvidiaReflex", 0.),
            ("amdAntiLag", 0.),
        ] {
            assert_eq!(
                defaults[fields.iter().position(|f| f.path == path).unwrap()],
                expected
            );
        }
    }

    #[test]
    fn external_options_are_not_sent_to_the_native_bridge() {
        let fields = schema();
        let values = vec![0.; fields.len()];
        let native = super::native_values(&values);
        assert_eq!(fields[native.len() - 1].path, "finalFpsOnly");
        assert_eq!(fields[native.len()].path, "nextBoostHud");
        assert_eq!(fields[native.len() + 1].path, "nextBoostLowDelay");
    }
    #[test]
    fn switching_methods_keeps_settings_valid() {
        let fields = super::schema();
        let mut values: Vec<_> = fields.iter().map(|field| field.initial).collect();
        let index = |path| fields.iter().position(|field| field.path == path).unwrap();
        values[index("frameGenerationBackend")] = 1.;
        values[index("multiplier")] = 8.;
        values[index("antiAlias.method")] = 2.;
        values[index("antiAlias.quality")] = 3.;
        super::normalize(&fields, &mut values);
        assert_eq!(values[index("multiplier")], 4.);
        assert_eq!(values[index("antiAlias.quality")], 0.);
    }

    #[test]
    fn external_generators_limit_saved_internal_multiplier() {
        let fields = super::schema();
        let mut values: Vec<_> = fields.iter().map(|field| field.initial).collect();
        let index = |path| fields.iter().position(|field| field.path == path).unwrap();
        let backend = index("frameGenerationBackend");
        assert!(fields[backend].max >= 11.);
        for id in 9..=11 {
            values[backend] = id as f32;
            values[index("multiplier")] = 8.;
            super::normalize(&fields, &mut values);
            assert_eq!(values[index("multiplier")], 6.);
        }
    }

    #[test]
    fn retired_xmx_selection_loads_with_generation_disabled() {
        let fields = super::schema();
        let mut values: Vec<_> = fields.iter().map(|field| field.initial).collect();
        let backend = fields
            .iter()
            .position(|f| f.path == "frameGenerationBackend")
            .unwrap();
        let multiplier = fields.iter().position(|f| f.path == "multiplier").unwrap();
        values[backend] = 8.;
        values[multiplier] = 4.;
        super::normalize(&fields, &mut values);
        assert_eq!((values[backend], values[multiplier]), (4., 1.));
    }

    #[test]
    fn valid_schema() {
        let fields = super::schema();
        let mut paths = std::collections::HashSet::new();
        for f in fields {
            assert!(
                paths.insert(f.path) && f.min <= f.initial && f.initial <= f.max && f.step > 0.
            );
        }
    }
}
