const DEADBAND: u8 = 3;

pub struct Profile {
    name: &'static str,
    minimum_percent: f64,
    lux_scale: f64,
    gain: f64,
    reach_full_brightness: bool,
}

pub const DEFAULT: Profile = Profile {
    name: "default",
    minimum_percent: 10.0,
    lux_scale: 10.0,
    gain: 25.0 / std::f64::consts::LN_10,
    reach_full_brightness: false,
};

// Each calibration supplies coefficients for minimum + gain * ln(1 + lux / scale).
const PROFILES: &[Profile] = &[
    DEFAULT,
    Profile {
        name: "framework-13-amd-7040",
        minimum_percent: 10.0,
        lux_scale: 1.0,
        gain: 11.25,
        reach_full_brightness: true,
    },
];

impl Profile {
    pub fn named(name: &str) -> Option<&'static Self> {
        PROFILES.iter().find(|profile| profile.name == name)
    }

    pub fn target(&self, lux: f64) -> u8 {
        let percent = self.minimum_percent + self.gain * (lux / self.lux_scale).ln_1p();
        percent.round().min(100.0) as u8
    }

    pub fn should_adjust(&self, last: u8, target: u8) -> bool {
        last.abs_diff(target) >= DEADBAND
            || (self.reach_full_brightness && last < 100 && target == 100)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_matches_original_curve_and_deadband() {
        let profile = Profile::named("default").unwrap();
        for lux in [0.0, 0.1, 1.0, 22.0, 25.0, 500.0, 3355.0, 100000.0_f64] {
            let original = (10.0 + 25.0 * (1.0 + lux / 10.0).log10()).round().min(100.0) as u8;
            assert_eq!(profile.target(lux), original);
        }
        assert!(!profile.should_adjust(98, 100));
        assert!(profile.should_adjust(97, 100));
    }

    #[test]
    fn amd_7040_calibration_reaches_full_brightness() {
        let profile = Profile::named("framework-13-amd-7040").unwrap();
        assert_eq!(profile.target(0.0), 10);
        assert_eq!(profile.target(25.0), 47);
        assert_eq!(profile.target(3355.0), 100);
        assert!(profile.should_adjust(99, 100));
        assert!(!profile.should_adjust(100, 100));
    }
}
