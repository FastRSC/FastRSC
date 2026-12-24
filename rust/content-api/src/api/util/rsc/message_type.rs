// Translated from fastrsc/content/api/util/rsc/MessageType.java by tools/content-tools (RustPort); not edited by hand.

#[allow(unused_imports)]
use crate::prelude::*;

java_enum!(MessageType {
    GAME,
    PRIVATE_RECIEVE,
    PRIVATE_SEND,
    QUEST,
    CHAT,
    FRIEND_STATUS,
    TRADE,
    INVENTORY,
    GLOBAL_CHAT,
    CLAN_CHAT
});
/// The static fields of `MessageType` that are no constants, one set per world.
pub struct MessageTypeStatics {
    pub map: Field<Arr<Option<MessageType>>>,
}
impl Statics for MessageTypeStatics {
    fn init(cx: &Cx) -> Result<Self> {
        #[allow(unused_mut)]
        let mut st_map: Arr<Option<MessageType>>;
        let mut cap: i32 = 0;
        for t in MessageType::values().to_vec() {
            cap = (1 + t.get_rs_id()).max(cap);
        }
        st_map = Arr::filled(cap, None)?;
        for t in MessageType::values().to_vec() {
            if t.get_rs_id() >= 0 {
                st_map.set(t.get_rs_id(), Some(t))?;
            }
        }
        Ok(MessageTypeStatics { map: Field::new(st_map) })
    }
}
impl MessageType {
    pub const fn rs_id(self) -> i32 {
        match self {
            MessageType::GAME => 0,
            MessageType::PRIVATE_RECIEVE => 1,
            MessageType::PRIVATE_SEND => 2,
            MessageType::QUEST => 3,
            MessageType::CHAT => 4,
            MessageType::FRIEND_STATUS => 5,
            MessageType::TRADE => 6,
            MessageType::INVENTORY => 7,
            MessageType::GLOBAL_CHAT => 8,
            MessageType::CLAN_CHAT => 9,
        }
    }
    pub const fn color(self) -> &'static str {
        match self {
            MessageType::GAME => "@whi@",
            MessageType::PRIVATE_RECIEVE => "@cya@",
            MessageType::PRIVATE_SEND => "@cya@",
            MessageType::QUEST => "@whi@",
            MessageType::CHAT => "@yel@",
            MessageType::FRIEND_STATUS => "@cya@",
            MessageType::TRADE => "@whi@",
            MessageType::INVENTORY => "@whi@",
            MessageType::GLOBAL_CHAT => "@yel@",
            MessageType::CLAN_CHAT => "@yel@",
        }
    }
    pub fn lookup(cx: &Cx, rs_id: i32) -> Result<Option<MessageType>> {
        if (rs_id >= 0) && (rs_id < cx.statics::<MessageTypeStatics>()?.map.get().len()) {
            return Ok(cx.statics::<MessageTypeStatics>()?.map.get().get(rs_id)?);
        }
        return Ok(None);
    }
    pub const fn get_rs_id(self) -> i32 {
        self.rs_id()
    }
}
