use crate::shape::record;

record! {
    /// One quest plugin: the four values its `QuestInterface` answers (`QuestInterface.java:11-32`).
    ///
    /// `quest_points`: what completing it is worth: `QuestRewardRegistrar`'s table, the same on every config
    /// (`QuestRewardRegistrar.java:36-426`)
    ///
    /// `plugin`: the plugin class upstream registers it from, whose place in `plugins.jar` decides its place in the
    /// list
    #[derive(Eq)]
    pub struct Quest {
        pub id: i32,
        pub name: String,
        pub members: bool,
        pub quest_points: i32,
        pub plugin: String,
    }
}
