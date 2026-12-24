// Translated from fastrsc/content/plugins/authentic/minigames/kittencare/KittenIndicator.java by tools/content-tools (RustPort); not edited by hand.

#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

java_enum!(KittenIndicator {
    KITTEN_NONE,
    KITTEN_LONELINESS_1,
    KITTEN_LONELINESS_2,
    KITTEN_LONELINESS_3,
    KITTEN_LONELINESS_4,
    KITTEN_HUNGER_1,
    KITTEN_HUNGER_2,
    KITTEN_HUNGER_3,
    KITTEN_HUNGER_4
});
/// The fields of a constant of `KittenIndicator`.
pub struct KittenIndicatorData {
    pub signal: Field<Option<String>>,
    pub interpretation: Field<Option<Arr<String>>>,
}
/// The constants' fields in declaration order, one set per world: made at first use, as the enum's class is initialized.
pub struct KittenIndicatorConstants(Vec<Rc<KittenIndicatorData>>);
impl Statics for KittenIndicatorConstants {
    fn init(cx: &Cx) -> Result<Self> {
        Ok(KittenIndicatorConstants(vec![
            KittenIndicator::make(cx, None, None)?,
            KittenIndicator::make(cx, Some("@yel@kitten: miaow!".to_string()), None)?,
            KittenIndicator::make(
                cx,
                Some("@yel@kitten: miaow!".to_string()),
                Some(arr!["your kitten wants some attention".to_string(),]),
            )?,
            KittenIndicator::make(
                cx,
                Some("@yel@kitten: miaaaaow!".to_string()),
                Some(arr!["your kitten is feeling lonely".to_string(),]),
            )?,
            KittenIndicator::make(
                cx,
                None,
                Some(arr!["your kitten has ran off".to_string(), "your kitten was feeling lonely".to_string(),]),
            )?,
            KittenIndicator::make(cx, Some("you hear a purring".to_string()), None)?,
            KittenIndicator::make(
                cx,
                Some("you hear a purring".to_string()),
                Some(arr!["your kitten is hungry".to_string(),]),
            )?,
            KittenIndicator::make(
                cx,
                Some("you hear a loud meow".to_string()),
                Some(arr!["your kitten is really hungry".to_string(),]),
            )?,
            KittenIndicator::make(
                cx,
                Some("your kitten has ran off to look for food".to_string()),
                Some(arr!["to find some food".to_string(),]),
            )?,
        ]))
    }
}
impl KittenIndicator {
    fn make(cx: &Cx, signal: Option<String>, interpretation: Option<Arr<String>>) -> Result<Rc<KittenIndicatorData>> {
        #[allow(unused_mut)]
        let mut this_signal: Option<String> = None;
        #[allow(unused_mut)]
        let mut this_interpretation: Option<Arr<String>> = None;
        this_signal = signal.clone();
        this_interpretation = interpretation.clone();
        Ok(Rc::new(KittenIndicatorData {
            signal: Field::new(this_signal),
            interpretation: Field::new(this_interpretation),
        }))
    }
    /// This constant's fields.
    pub fn d(self, cx: &Cx) -> Result<Rc<KittenIndicatorData>> {
        Ok(cx.statics::<KittenIndicatorConstants>()?.0[self as usize].clone())
    }
    pub fn get_signal(self, cx: &Cx) -> Result<Option<String>> {
        return Ok(self.d(cx)?.signal.get());
    }
    pub fn get_interpretation(self, cx: &Cx) -> Result<Option<Arr<String>>> {
        return Ok(self.d(cx)?.interpretation.get());
    }
}
