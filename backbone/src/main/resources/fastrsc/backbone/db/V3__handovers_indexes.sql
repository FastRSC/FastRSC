-- handovers keeps its indexes by giver and by taker, the lookups of a character's items. The one by (realm, item_id, at)
-- went into every hand-over's save for a query no tool makes; a query by item scans the months it names.
DROP INDEX handovers_item;
