pub struct QuestPoints;

impl QuestPoints {
    /// The quest points each quest awards, indexed by server quest id.
    ///
    /// @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/plugins/com/openrsc/server/plugins/shared/QuestRewardRegistrar.java#L37">QuestRewardRegistrar.init</a>
    #[rustfmt::skip]
    pub const REWARDS: [i32; 52] = [
        3, 1, 3, 1, 1, 5, 4, 1, 2, 3, 5, 1, 1, 1, 3, 1, 2, 4, 3, 1,
        4, 6, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 1, 4, 1, 1, 1, 3, 1, 5,
        2, 5, 2, 2, 4, 1, 3, 2, 1, 4, 1, 2,
    ];

    /// The quest points of every quest whose stage, as `stage_of` answers it by quest id, is complete; the server
    /// totals them the same way.
    ///
    /// @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/df86308af/server/src/com/openrsc/server/model/entity/player/Player.java#L1404">Player.calculateQuestPoints</a>
    pub fn total(stage_of: impl Fn(i32) -> i32) -> i32 {
        let mut total = 0i32;
        for (q, &reward) in QuestPoints::REWARDS.iter().enumerate() {
            if reward != 0 && stage_of(q as i32) < 0 {
                total += reward;
            }
        }
        total
    }
}
