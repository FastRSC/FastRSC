//! `fastrsc.server.market.Listing`, upstream's `MarketItem` (content/market/MarketItem.java): one auction as the
//! market's cache and its tasks hold it, a copy of its row. `seller` is the seller's database id, `time` wall
//! seconds.

/// `MarketItem.TIME_LIMIT`, in seconds: no auction expires (MarketItem.java:4-6).
pub const TIME_LIMIT: i64 = i32::MAX as i64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listing {
    pub auction_id: i32,
    pub catalog_id: i32,
    pub amount: i32,
    pub amount_left: i32,
    pub price: i32,
    pub seller: i32,
    pub seller_name: String,
    pub buyers: String,
    pub time: i64,
}

impl Listing {
    /// `MarketItem.getHoursLeft` (MarketItem.java:62-71, on wall time): whole hours to the expiry, 0 once past it.
    /// The open packet writes it as a byte, so it wraps there.
    pub fn hours_left(&self, now_ms: i64) -> i32 {
        let diff = self.time.wrapping_add(TIME_LIMIT).wrapping_sub(now_ms.wrapping_div(1000));
        if diff < 0 {
            return 0;
        }
        (diff / 60 / 60) as i32
    }

    /// `MarketItem.hasExpired` (MarketItem.java:105-107).
    pub fn has_expired(&self, now_ms: i64) -> bool {
        self.hours_left(now_ms) <= 0
    }
}
