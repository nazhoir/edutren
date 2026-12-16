/// Runtime profile driver. Lite runs on one box, Scale enables L2 cache and object storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeProfile {
    Lite,
    Scale,
}

impl RuntimeProfile {
    pub fn parse(value: &str) -> Self {
        if value.trim().eq_ignore_ascii_case("scale") {
            Self::Scale
        } else {
            Self::Lite
        }
    }

    pub fn from_env() -> Self {
        Self::parse(&std::env::var("APP_PROFILE").unwrap_or_default())
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Lite => "lite",
            Self::Scale => "scale",
        }
    }

    pub const fn settings(self) -> ProfileSettings {
        match self {
            Self::Lite => ProfileSettings {
                l1_cache: true,
                l2_redis: false,
                object_storage: false,
                queue: "skip_locked",
                max_db_connections: 10,
            },
            Self::Scale => ProfileSettings {
                l1_cache: true,
                l2_redis: true,
                object_storage: true,
                queue: "redis",
                max_db_connections: 40,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProfileSettings {
    pub l1_cache: bool,
    pub l2_redis: bool,
    pub object_storage: bool,
    pub queue: &'static str,
    pub max_db_connections: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_value_falls_back_to_lite() {
        assert_eq!(RuntimeProfile::parse("anything"), RuntimeProfile::Lite);
    }

    #[test]
    fn lite_uses_local_only_services() {
        let settings = RuntimeProfile::Lite.settings();
        assert!(settings.l1_cache);
        assert!(!settings.l2_redis);
        assert!(!settings.object_storage);
        assert_eq!(settings.queue, "skip_locked");
    }

    #[test]
    fn scale_enables_l2_and_storage() {
        let settings = RuntimeProfile::parse("SCALE").settings();
        assert!(settings.l2_redis);
        assert!(settings.object_storage);
        assert_eq!(settings.queue, "redis");
        assert!(settings.max_db_connections > RuntimeProfile::Lite.settings().max_db_connections);
    }
}
