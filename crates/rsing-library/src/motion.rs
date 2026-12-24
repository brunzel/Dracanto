//! Stable persisted presentation preference, independent of scoring and media.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MotionMode {
    Reduced,
    #[default]
    Normal,
    Vivid,
}
impl MotionMode {
    pub fn code(self) -> &'static str {
        match self {
            Self::Reduced => "reduced",
            Self::Normal => "normal",
            Self::Vivid => "vivid",
        }
    }
    pub fn from_code(code: &str) -> Self {
        match code {
            "reduced" => Self::Reduced,
            "vivid" => Self::Vivid,
            _ => Self::Normal,
        }
    }
    pub fn cycle(self, delta: i32) -> Self {
        let index = match self {
            Self::Reduced => 0_i64,
            Self::Normal => 1,
            Self::Vivid => 2,
        };
        [Self::Reduced, Self::Normal, Self::Vivid]
            [(index + i64::from(delta)).rem_euclid(3) as usize]
    }
}
