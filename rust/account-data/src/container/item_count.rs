/// Something that holds items and can say how many of each.
pub trait ItemCount: Send + Sync {
    /// How much of `item_id` is held. An `i64`: the server splits a stack that would pass `i32::MAX` into a second
    /// one, so even one bank can hold more than an int.
    ///
    /// @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/container/Bank.java#L97">Bank.add</a>
    fn count(&self, item_id: i32) -> i64;

    fn has(&self, item_id: i32) -> bool;

    /// Whether at least `amount` is held; true for any `amount` of zero or less.
    fn has_amount(&self, item_id: i32, amount: i64) -> bool {
        self.count(item_id) >= amount
    }
}

/// `ItemCount.toInt`: `total` narrowed to an int, saturating at the int range instead of wrapping.
pub fn to_int(total: i64) -> i32 {
    total.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}
