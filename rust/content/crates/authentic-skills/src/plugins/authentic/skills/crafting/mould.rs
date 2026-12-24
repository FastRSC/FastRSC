// Translated from fastrsc/content/plugins/authentic/skills/crafting/Mould.java by tools/content-tools (RustPort); not edited by hand.

#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;

pub struct Mould {
    me: Weak<Mould>,
    pub menu_string: Field<Option<String>>,
    pub item_id: Field<i32>,
    pub fail_string: Field<Option<String>>,
}
impl Mould {
    pub fn new(cx: &Cx, menu_string: String, item_id: i32, fail_string: String) -> Result<Rc<Mould>> {
        #[allow(unused_mut)]
        let mut this_menu_string: Option<String> = None;
        #[allow(unused_mut)]
        let mut this_item_id: i32 = 0;
        #[allow(unused_mut)]
        let mut this_fail_string: Option<String> = None;
        this_menu_string = Some(menu_string.clone());
        this_item_id = item_id;
        this_fail_string = Some(fail_string.clone());
        Ok(Rc::new_cyclic(|me| Mould {
            me: me.clone(),
            menu_string: Field::new(this_menu_string),
            item_id: Field::new(this_item_id),
            fail_string: Field::new(this_fail_string),
        }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<Mould> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
}
