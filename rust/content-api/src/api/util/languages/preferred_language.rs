// Translated from fastrsc/content/api/util/languages/PreferredLanguage.java by tools/content-tools (RustPort); not edited by hand.

#[allow(unused_imports)]
use crate::prelude::*;

java_enum!(PreferredLanguage {
    NONE_SET,
    ENGLISH_UK_MALE,
    ENGLISH_UK_FEMALE,
    ENGLISH_UK_FEMALE_FIXED,
    ENGLISH_UK_GENDER_NEUTRAL,
    ENGLISH_UK_FIXED_GRAMMAR_MALE,
    ENGLISH_UK_FIXED_GRAMMAR_FEMALE,
    ENGLISH_UK_FIXED_GRAMMAR_FEMALE_FIXED,
    ENGLISH_UK_FIXED_GRAMMAR_GENDER_NEUTRAL
});
/// The static fields of `PreferredLanguage` that are no constants, one set per world.
pub struct PreferredLanguageStatics {
    pub by_locale: Field<Map<String, PreferredLanguage>>,
}
impl Statics for PreferredLanguageStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_by_locale: Map<String, PreferredLanguage> = Map::hash();
        for lang in PreferredLanguage::values().to_vec() {
            if st_by_locale.put(lang.get_locale_name().to_string(), lang).is_some() {
                return Err(Fault::with(
                    Throwable::IllegalArgumentException,
                    format!("duplicate locale: {}", lang.get_locale_name().to_string()),
                ));
            }
        }
        Ok(PreferredLanguageStatics { by_locale: Field::new(st_by_locale) })
    }
}
impl PreferredLanguage {
    pub const fn locale_name(self) -> &'static str {
        match self {
            PreferredLanguage::NONE_SET => "None",
            PreferredLanguage::ENGLISH_UK_MALE => "en_UK_male",
            PreferredLanguage::ENGLISH_UK_FEMALE => "en_UK_female",
            PreferredLanguage::ENGLISH_UK_FEMALE_FIXED => "en_UK_female_no_misgender",
            PreferredLanguage::ENGLISH_UK_GENDER_NEUTRAL => "en_UK_gender_neutral",
            PreferredLanguage::ENGLISH_UK_FIXED_GRAMMAR_MALE => "en_UK_male_proper",
            PreferredLanguage::ENGLISH_UK_FIXED_GRAMMAR_FEMALE => "en_UK_female_proper",
            PreferredLanguage::ENGLISH_UK_FIXED_GRAMMAR_FEMALE_FIXED => "en_UK_female_no_misgender_proper",
            PreferredLanguage::ENGLISH_UK_FIXED_GRAMMAR_GENDER_NEUTRAL => "en_UK_gender_neutral_proper",
        }
    }
    pub const fn get_locale_name(self) -> &'static str {
        self.locale_name()
    }
    pub fn get_by_locale_name(cx: &Cx, locale_name: Option<String>) -> Result<PreferredLanguage> {
        return Ok(cx
            .statics::<PreferredLanguageStatics>()?
            .by_locale
            .get()
            .get_or_default(&nn(&locale_name)?, PreferredLanguage::NONE_SET));
    }
}
