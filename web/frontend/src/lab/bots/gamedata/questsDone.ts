// The cache keys a quest's completion leaves that content reads once it is done: what a character that has just
// finished the quest holds, so that one the lab starts with the quest done is in a state play could have left it in.
// Written by hand from the quest plugins; quests.test.ts holds each key and value to a write the plugins make
// (questScan.ts). A key whose value at the end turns on the player's own choice has the fullest completion's: Hazeel's
// good side, Dragon slayer's shortcut found and the ship left at Crandor, a reward scroll read. A script's own `cache`
// replaces any of them.

/** By quest name, as the quest list names it: by its done stage, each cache key and value its completion leaves. */
export const QUEST_DONE_CACHE: Readonly<
    Partial<Record<string, Readonly<Partial<Record<number, Readonly<Record<string, number | boolean>>>>>>>
> = {
    // The weaponsmaster of the gang's hideout attacks a player of no gang; Reldo's talk of the book is for one who read it.
    "Shield of Arrav": {[-1]: {arrav_gang: 1, read_arrav: true}, [-2]: {arrav_gang: 0, read_arrav: true}},
    // The ship, bought and with Ned aboard: the Lumbridge Lady boards only an owner, and Ned on it shows only to one
    // who hired him. The secret door out of Crandor found, and the ship left there.
    "Dragon slayer": {[-1]: {owns_ship: true, ned_hired: true, crandor_shortcut: true, lumb_lady: 1}},
    // Fountain searched again: the poisoned piranhas, not a new pressure gauge.
    "Ernest the chicken": {[-1]: {poisoned_fountain: true}},
    "Prince Ali rescue": {[-1]: {joe_is_drunk: true}},
    // Ceril's side: each of the quest's people talks to a done player by the side taken.
    "The Hazeel Cult (members)": {[-1]: {good_side: true}},
    // The Phoenix Gang's way, as Shield of Arrav's -1 is: Alfonse's word for its members.
    "Hero's quest (members)": {[-1]: {pheonix_mission: true}},
    // The reward's scroll read: Ardougne teleport is cast only by one who read it.
    "Plague City (members)": {[-1]: {ardougne_scroll: true}},
    // The steel gauntlets the quest gives; a son enchants them after. Death gives a lost pair back by it.
    "Family crest (members)": {[-1]: {famcrest_gauntlets: 0}},
    "Jungle potion (members)": {[-1]: {jungle_completed: true}},
    // Over the wall once: the Khazard commander attacks only on the first climb.
    "Tree Gnome Village (members)": {[-1]: {over_gnomefield_wall: true}},
    // Iban's staff as Koftik gives it and its recharge leaves it: with no count the blast has no limit.
    "Underground pass (members)": {[-1]: {"Iban blast_casts": 25}},
    // The guard's riddle answered, and the teleport's scroll read.
    "Watchtower (members)": {[-1]: {city_guard_riddle: true, watchtower_scroll: true}},
    // The free makeover and Sedridor's talk after the quest, each the reward's.
    "Peeling the Onion": {[-1]: {ogre_makeover_voucher: true, sedridor_post_kresh_quest_dialogue: true}},
};
