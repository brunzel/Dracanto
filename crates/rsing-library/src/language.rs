//! Stable persisted language identifiers and native settings labels.

/// Stable identifiers in settings files, in the order of [`Language::ALL`].
pub const PERSISTED_LANGUAGE_CODES: [&str; 21] = [
    "en", "de", "es", "fr", "it", "zh-Hans", "hi", "bn", "pt-BR", "id", "ru", "ja", "pcm", "mr",
    "vi", "te", "sw", "ha", "tr", "tl", "ta",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(usize)]
pub enum Language {
    #[default]
    English,
    German,
    Spanish,
    French,
    Italian,
    ChineseSimplified,
    Hindi,
    Bengali,
    PortugueseBrazil,
    Indonesian,
    Russian,
    Japanese,
    NigerianPidgin,
    Marathi,
    Vietnamese,
    Telugu,
    Swahili,
    Hausa,
    Turkish,
    Tagalog,
    Tamil,
}
impl Language {
    pub const ALL: [Self; 21] = [
        Self::English,
        Self::German,
        Self::Spanish,
        Self::French,
        Self::Italian,
        Self::ChineseSimplified,
        Self::Hindi,
        Self::Bengali,
        Self::PortugueseBrazil,
        Self::Indonesian,
        Self::Russian,
        Self::Japanese,
        Self::NigerianPidgin,
        Self::Marathi,
        Self::Vietnamese,
        Self::Telugu,
        Self::Swahili,
        Self::Hausa,
        Self::Turkish,
        Self::Tagalog,
        Self::Tamil,
    ];
    pub fn code(self) -> &'static str {
        PERSISTED_LANGUAGE_CODES[self as usize]
    }
    pub fn native_name(self) -> &'static str {
        [
            "English",
            "Deutsch",
            "Español",
            "Français",
            "Italiano",
            "简体中文",
            "हिन्दी",
            "বাংলা",
            "Português (Brasil)",
            "Bahasa Indonesia",
            "Русский",
            "日本語",
            "Naijá",
            "मराठी",
            "Tiếng Việt",
            "తెలుగు",
            "Kiswahili",
            "Hausa",
            "Türkçe",
            "Tagalog",
            "தமிழ்",
        ][self as usize]
    }
    pub fn from_code(code: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|l| l.code() == code)
            .unwrap_or_default()
    }
    pub fn cycle(self, delta: i32) -> Self {
        Self::ALL[(self as i64 + i64::from(delta)).rem_euclid(Self::ALL.len() as i64) as usize]
    }
}
