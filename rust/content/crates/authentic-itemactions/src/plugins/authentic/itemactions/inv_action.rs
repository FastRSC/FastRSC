// Translated from fastrsc/content/plugins/authentic/itemactions/InvAction.java by tools/content-tools (RustPort); not edited by hand.

use fastrsc_content_api::api::constants::item_id::ItemId;
use fastrsc_content_api::api::constants::skill;
use fastrsc_content_api::api::model::container::item::Item;
use fastrsc_content_api::api::model::entity::player::player::Player;
use fastrsc_content_api::api::net::rsc::action_sender;
use fastrsc_content_api::api::plugins::functions::addstat;
use fastrsc_content_api::api::plugins::functions::delay;
use fastrsc_content_api::api::plugins::functions::get_current_level;
use fastrsc_content_api::api::plugins::functions::give;
use fastrsc_content_api::api::plugins::functions::healstat;
use fastrsc_content_api::api::plugins::functions::ifheld;
use fastrsc_content_api::api::plugins::functions::in_array_object_objects;
use fastrsc_content_api::api::plugins::functions::mes;
use fastrsc_content_api::api::plugins::functions::multi_player_strs;
use fastrsc_content_api::api::plugins::functions::say;
use fastrsc_content_api::api::plugins::functions::substat;
use fastrsc_content_api::api::plugins::triggers::op_inv_trigger::OpInvTrigger;
use fastrsc_content_api::api::util::rsc::data_conversions;
#[allow(unused_imports)]
use fastrsc_content_api::prelude::*;
use fastrsc_content_common::plugins::authentic::skills::firemaking::firemaking::Firemaking;

pub struct InvAction {
    me: Weak<InvAction>,
}
impl InvAction {
    pub fn new(cx: &Cx) -> Result<Rc<InvAction>> {
        Ok(Rc::new_cyclic(|me| InvAction { me: me.clone() }))
    }
    /// This instance, to hand to what outlives the call.
    #[allow(dead_code)]
    pub fn rc(&self) -> Rc<InvAction> {
        self.me.upgrade().expect("a plugin instance is held by an Rc")
    }
    pub fn handle_oyster(&self, cx: &Cx, player: Player, oyster: i32) -> Result<()> {
        player.message(cx, Some("you open the oyster shell"))?;
        if data_conversions::random(cx, 0, 10)? == 1 {
            if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, oyster)?))? == ((-1) as i64) {
                return Ok(());
            }
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new(cx, ItemId::OYSTER_PEARLS.id())?))?;
        } else {
            if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, oyster)?))? == ((-1) as i64) {
                return Ok(());
            }
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new(cx, ItemId::EMPTY_OYSTER.id())?))?;
        }
        Ok(())
    }
    pub fn handle_scrumpled_piece_of_paper(&self, cx: &Cx, player: Player) -> Result<()> {
        action_sender::send_box(cx, Some(player), &"@gre@*** Delicious Ugthanki Kebab *** % %Ingredients : Cooked Ugthanki meat %Flour %Water %Onion %Tomato % %@yel@The Ugthanki meat should be nicely grilled. %@yel@Next take the flour and water and make some Pitta Bread. %@yel@You'll need a range to do this. % %@yel@Take an onion and chop it into a bowl. %@yel@Take a tomato and chop it into the onion mixture. %@yel@Chop the meat into the Onion and Tomato mixture. %@yel@Finally fill the pitta bread with the Ugthanki, Onion and %@yel@Tomato mixture to make your delicious Ugthanki Kebab.".to_string(), true)?;
        Ok(())
    }
    pub fn handle_astrology_book(&self, cx: &Cx, player: Player) -> Result<()> {
        action_sender::send_box(cx, Some(player), &"THE TALE OF SCORPIUS: %A HISTORY OF ASTROLOGY IN RUNESCAPE. %At the start of the Fourth age, A learned man by the name of Scorpius, known well for his powers of vision and magic, sought communion with the gods of the world. After many years of study he developed a machine infused with magical power, that had the ability to pierce into the very heavens itself, a huge eye that gave the user sight like never before. As Time passed Scorpius grew adept at his skill, and followed the star movements themselves which he mapped and named, and are still used to this very day. Before long Scorpius used his knowledge for predicting the future and gaining dark knowledge. Years after his death, the plans of Scorpius were uncovered at an ancient Zamorakian worship site, and the heavenly eye was again constructed. Since then many have learned the ways of the Astrologer. Some claim his ghost still wanders ever seeking his master Zamorak, and will grant those adept in the arts of the Astrologer a blessing of power. Here ends the tale of how Astrology entered the known world.".to_string(), true)?;
        Ok(())
    }
    pub async fn handle_barcrawl_card(&self, cx: &Cx, player: Player) -> Result<()> {
        if ((((player.get_cache(cx)?.has_key(cx, Some("barone"))?
            && player.get_cache(cx)?.has_key(cx, Some("bartwo"))?)
            && player.get_cache(cx)?.has_key(cx, Some("barthree"))?)
            && player.get_cache(cx)?.has_key(cx, Some("barfour"))?)
            && player.get_cache(cx)?.has_key(cx, Some("barfive"))?)
            && player.get_cache(cx)?.has_key(cx, Some("barsix"))?
        {
            player.message(cx, Some("You are to drunk to be able to read the barcrawl card"))?;
            return Ok(());
        }
        mes(cx, &["The official Alfred Grimhand barcrawl"])?;
        delay(cx, 3).await?;
        player.message(
            cx,
            (if !player.get_cache(cx)?.has_key(cx, Some("barone"))? {
                Some("The jolly boar inn - not completed".to_string())
            } else {
                Some("The jolly boar inn - completed".to_string())
            })
            .as_deref(),
        )?;
        delay(cx, 2).await?;
        player.message(
            cx,
            (if !player.get_cache(cx)?.has_key(cx, Some("bartwo"))? {
                Some("The blue moon inn - not completed".to_string())
            } else {
                Some("The blue moon inn - completed".to_string())
            })
            .as_deref(),
        )?;
        delay(cx, 2).await?;
        player.message(
            cx,
            (if !player.get_cache(cx)?.has_key(cx, Some("barthree"))? {
                Some("The rising sun - not completed".to_string())
            } else {
                Some("The rising sun - completed".to_string())
            })
            .as_deref(),
        )?;
        delay(cx, 2).await?;
        player.message(
            cx,
            (if !player.get_cache(cx)?.has_key(cx, Some("barfour"))? {
                Some("The dead man's chest - not completed".to_string())
            } else {
                Some("The dead man's chest - completed".to_string())
            })
            .as_deref(),
        )?;
        delay(cx, 2).await?;
        player.message(
            cx,
            (if !player.get_cache(cx)?.has_key(cx, Some("barfive"))? {
                Some("The forester's arms - not completed".to_string())
            } else {
                Some("The forester's arms - completed".to_string())
            })
            .as_deref(),
        )?;
        delay(cx, 2).await?;
        player.message(
            cx,
            (if !player.get_cache(cx)?.has_key(cx, Some("barsix"))? {
                Some("The rusty anchor - not completed".to_string())
            } else {
                Some("The rusty anchor - completed".to_string())
            })
            .as_deref(),
        )?;
        Ok(())
    }
    pub async fn handle_instruction_manual(&self, cx: &Cx, player: Player) -> Result<()> {
        let mut options: Arr<Option<String>>;
        options = arr![
            Some("Constructing the cannon".to_string()),
            Some("Making ammo".to_string()),
            Some("firing the cannon".to_string()),
            Some("warrenty".to_string()),
        ];
        mes(cx, &["the manual has four pages"])?;
        delay(cx, 3).await?;
        let option: i32 = multi_player_strs(cx, player, &options.to_vec()).await?;
        /*if (player.isBusy()) {
            return;
        }*/
        if option == 0 {
            action_sender::send_box(cx, Some(player), &"Constructing the cannon% %To construct the cannon, firstly set down Dwarf cannon base on the ground.% %Next add the Dwarf cannon stand to the Dwarf cannon base.% %Then add the Dwarf cannon barrels (this can be tiring work).% %Last of all add the Dwarf cannon furnace which powers the cannon.% %You should now have a fully set up dwarf multi cannon ready to go splat some nasty creatures.% % % %@red@WARNING: You should be well rested before attempting to @red@lift the heavy cannon".to_string(), true)?;
        } else if option == 1 {
            action_sender::send_box(cx, Some(player), &"Making ammo% %The ammo for the cannon is made from steel bars.% %Firstly you must heat up a steel bar in a furnace% %Then pour the molten steel into a cannon ammo mould% %You should now have a ready to fire multi cannon ball% %".to_string(), true)?;
        } else if option == 2 {
            action_sender::send_box(cx, Some(player), &"Firing the cannon% %The cannon will only fire when monsters are available to target.% %If you are carrying enough ammo the multi cannon will fire up to 20 rounds before stopping.% %The cannon will automatically target non friendly creatures.% %@red@Warning - firing the cannon is exhausting work and can @red@leave adventurers too fatigued to carry the cannon, so @red@rest well before using".to_string(), true)?;
        } else if option == 3 {
            action_sender::send_box(cx, Some(player), &"@red@Dwarf cannon warrenty% %If your cannon is stolen or lost, after or during being set up, the dwarf engineer will happily replace the parts% %However cannon parts that were given away or dropped will not be replaced for free% %It is only possible to operate one cannon at a time% % % % % %by order of the dwarwven black guard".to_string(), true)?;
        }
        Ok(())
    }
    pub async fn handle_tree_gnome_translation(&self, cx: &Cx, player: Player) -> Result<()> {
        mes(cx, &["the book contains the alphabet..."])?;
        delay(cx, 3).await?;
        mes(cx, &["translated into the old gnome tounge"])?;
        delay(cx, 3).await?;
        // http://i.imgur.com/XmSmukw.png
        action_sender::send_box(cx, Some(player), &"@yel@A = @red@:v  @yel@B = @red@x:   @yel@C = @red@za% %@yel@D = @red@qe  @yel@E = @red@:::   @yel@F = @red@hb% %@yel@G = @red@qa  @yel@H = @red@x   @yel@I = @red@xa% %@yel@J = @red@ve  @yel@K = @red@vo   @yel@L = @red@va% %@yel@M = @red@ql  @yel@N = @red@ha   @yel@O = @red@ho% %@yel@P = @red@ni  @yel@Q = @red@na   @yel@R = @red@qi% %@yel@S = @red@sol  @yel@T = @red@lat   @yel@U = @red@z% %@yel@V = @red@::  @yel@W = @red@h:   @yel@X = @red@:i:% %@yel@Y = @red@im  @yel@Z = @red@dim% %".to_string(), true)?;
        Ok(())
    }
    pub async fn handle_gloughs_journal(&self, cx: &Cx, player: Player) -> Result<()> {
        player.message(cx, Some("the book contains several hurried notes"))?;
        let menu: i32 =
            multi_player_strs(cx, player, &["the migration failed", "they must be stopped", "gaining support"]).await?;
        if menu == 0 {
            action_sender::send_box(cx, Some(player), &"@red@The migration failed % %After spending half a century hiding underground you would think that the great migration would have improved life on runescape for tree gnomes. However, rather than the great liberation promised to us by king Healthorg at the end of the last age, we have been forced to live in hiding ,up trees or in the gnome maze, laughed at and mocked by man. Living in constant fear of human aggression, we are in a no better situation now then when we lived in the caves% %Change must come soon".to_string(), true)?;
        } else if menu == 1 {
            action_sender::send_box(cx, Some(player), &"@red@They must be stopped % %Today I heard of three more gnomes slain by Khazard's human troops for fun, I cannot control my anger % %Humanity seems to have aquired a level of arrogance comparable to that of zamorak, killing and pillaging at will. We are small and at heart not warriors, but something must be done, we will pickup arms and go forth into the human world. We will defend ourselves and we will pursue justice for all gnomes who fell at the hands of humans".to_string(), true)?;
        } else if menu == 2 {
            action_sender::send_box(cx, Some(player), &"@red@gaining support % %Some of the local gnomes seem strangly deluded about humans, many actually believe that humans are not all naturally evil but instead vary from person to person % %This sort of talk could be the end for the tree gnomes and i must continue to convince my fellow gnome folk the cold truth about these human creatures, how they will not stop until all gnome life is destroyed - unless  we can destroy them first".to_string(), true)?;
        }
        Ok(())
    }
    pub async fn handle_invoice(&self, cx: &Cx, player: Player) -> Result<()> {
        mes(cx, &["you open the invoice"])?;
        delay(cx, 3).await?;
        action_sender::send_box(cx, Some(player), &"@red@Order % %30 karamja battleships to be constructed in karamja % %Timber needed - 2000 tons % %Troops to be carried - 300".to_string(), true)?;
        Ok(())
    }
    pub async fn handle_gloughs_notes(&self, cx: &Cx, player: Player) -> Result<()> {
        mes(cx, &["the notes contain sketched maps and diagrams"])?;
        delay(cx, 3).await?;
        mes(cx, &["the text reads"])?;
        delay(cx, 3).await?;
        action_sender::send_box(cx, Some(player), &"@red@invasion % %Troops board three fleets at karamja % %Fleet one attacks misthalin from south % %Fleet two groups at crandor and attacks Asgarnia from west coast % %Fleet three sails north attack Kandarin from south rienforced by gnome foot soldiers leaving gnome stronghold % %All prisoners to be slain".to_string(), true)?;
        Ok(())
    }
    pub async fn handle_war_ship(&self, cx: &Cx, player: Player) -> Result<()> {
        mes(cx, &["you pretend to sail the ship across the floor"])?;
        delay(cx, 3).await?;
        mes(cx, &["you soon become very bored"])?;
        delay(cx, 3).await?;
        mes(cx, &["and realise you look quite silly"])?;
        delay(cx, 3).await?;
        Ok(())
    }
    pub async fn handle_diary(&self, cx: &Cx, player: Player) -> Result<()> {
        mes(cx, &["Pentember the 3rd"])?;
        delay(cx, 3).await?;
        mes(cx, &["The experiment is going well - moved it to the wooden shed in the garden"])?;
        delay(cx, 3).await?;
        mes(cx, &["It does too much damage in the house"])?;
        delay(cx, 3).await?;
        mes(cx, &["Pentember the 6th"])?;
        delay(cx, 3).await?;
        mes(cx, &["Don't want people getting in back garden to see the experiment"])?;
        delay(cx, 3).await?;
        mes(cx, &["A guy called Professer Odenstein is fitting me a new security system"])?;
        delay(cx, 3).await?;
        mes(cx, &["Pentember the 8th"])?;
        delay(cx, 3).await?;
        mes(cx, &["The security system is done - by zamorak is it contrived!"])?;
        delay(cx, 3).await?;
        mes(cx, &["Now to open my own back door"])?;
        delay(cx, 3).await?;
        mes(cx, &["I lure a rat out of a hole in the back porch"])?;
        delay(cx, 3).await?;
        mes(cx, &["I fit a magic curved piece of metal to its back"])?;
        delay(cx, 3).await?;
        mes(cx, &["The rat goes back in the hole, and the door unlocks"])?;
        delay(cx, 3).await?;
        mes(cx, &["The prof tells me that this is cutting edge technology!"])?;
        delay(cx, 3).await?;
        Ok(())
    }
    pub async fn handle_dry_sticks(&self, cx: &Cx, player: Player) -> Result<()> {
        player.message(cx, Some("you rub together the dry sticks"))?;
        if get_current_level(cx, Some(player), skill::firemaking(cx)?.id(cx)?)? < 30 {
            player.message(cx, Some("you need a firemaking level of 30 or above"))?;
            player.message(cx, Some("the sticks smoke momentarily then die out"))?;
            return Ok(());
        }
        mes(cx, &["The sticks catch alight"])?;
        delay(cx, 3).await?;
        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::UNLIT_TORCH.id())?))? != ((-1) as i64) {
            player.message(cx, Some("you place the smouldering twigs to your torch"))?;
            player.message(cx, Some("your torch lights"))?;
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new(cx, ItemId::LIT_TORCH.id())?))?;
            player.inc_exp(
                cx,
                skill::firemaking(cx)?.id(cx)?,
                Firemaking::get_exp(cx, player.get_skills(cx)?.get_max_stat(cx, skill::firemaking(cx)?.id(cx)?)?, 25)?,
                true,
            )?;
            if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::SEA_SLUG)? == 5)
                && (!player.get_cache(cx)?.has_key(cx, Some("lit_torch"))?)
            {
                player.get_cache(cx)?.store(cx, Some("lit_torch"), true)?;
            }
        } else {
            player.message(cx, Some("the sticks smoke momentarily then die out"))?;
        }
        Ok(())
    }
    pub async fn handle_scruffy_note(&self, cx: &Cx, player: Player) -> Result<()> {
        mes(cx, &["The handwriting on this note is very scruffy"])?;
        delay(cx, 3).await?;
        mes(cx, &["as far as you can make out it says"])?;
        delay(cx, 3).await?;
        mes(cx, &["Got a bncket of nnlk"])?;
        delay(cx, 3).await?;
        mes(cx, &["Tlen qrind sorne lhoculate"])?;
        delay(cx, 3).await?;
        mes(cx, &["vnith a pestal and rnortar"])?;
        delay(cx, 3).await?;
        mes(cx, &["ald the grourd dlocolate to tho milt"])?;
        delay(cx, 3).await?;
        mes(cx, &["fnales add 5cme snape gras5"])?;
        delay(cx, 3).await?;
        mes(cx, &["you guess it really says something slightly different"])?;
        delay(cx, 3).await?;
        Ok(())
    }
    pub async fn handle_magic_scroll(&self, cx: &Cx, player: Player) -> Result<()> {
        if player.get_cache(cx)?.has_key(cx, Some("ardougne_scroll"))?
            && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::PLAGUE_CITY)? == (-1))
        {
            mes(cx, &["The scroll crumbles to dust"])?;
            delay(cx, 3).await?;
        } else {
            mes(cx, &["You memorise what is written on the scroll"])?;
            delay(cx, 3).await?;
            mes(cx, &["You can now cast the Ardougne teleport spell"])?;
            delay(cx, 3).await?;
            mes(cx, &["Provided you have the required runes and magic level"])?;
            delay(cx, 3).await?;
            mes(cx, &["The scroll crumbles to dust"])?;
            delay(cx, 3).await?;
        }
        // The scroll may be gone by the end of the reading, a deliberate deviation (design §2, U182).
        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::MAGIC_SCROLL.id())?))? == ((-1) as i64) {
            return Ok(());
        }
        if !player.get_cache(cx)?.has_key(cx, Some("ardougne_scroll"))? {
            player.get_cache(cx)?.store(cx, Some("ardougne_scroll"), true)?;
        }
        Ok(())
    }
    pub async fn handle_spell_scroll(&self, cx: &Cx, player: Player) -> Result<()> {
        if player.get_cache(cx)?.has_key(cx, Some("watchtower_scroll"))?
            && (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? == (-1))
        {
            mes(cx, &["The scroll crumbles to dust"])?;
            delay(cx, 3).await?;
        } else {
            mes(cx, &["You memorise what is written on the scroll"])?;
            delay(cx, 3).await?;
            mes(cx, &["You can now cast the Watchtower teleport spell"])?;
            delay(cx, 3).await?;
            mes(cx, &["Provided you have the required runes and magic level"])?;
            delay(cx, 3).await?;
            mes(cx, &["The scroll crumbles to dust"])?;
            delay(cx, 3).await?;
        }
        // The scroll may be gone by the end of the reading, a deliberate deviation (design §2, U182).
        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::SPELL_SCROLL.id())?))? == ((-1) as i64) {
            return Ok(());
        }
        if !player.get_cache(cx)?.has_key(cx, Some("watchtower_scroll"))? {
            player.get_cache(cx)?.store(cx, Some("watchtower_scroll"), true)?;
        }
        Ok(())
    }
    pub async fn handle_tourist_guide(&self, cx: &Cx, player: Player) -> Result<()> {
        mes(cx, &["You read the guide"])?;
        delay(cx, 3).await?;
        say(
            cx,
            Some(player),
            None,
            &[
                "This book is your guide to the vibrant city of Ardougne",
                "Ardougne is an exciting modern city",
                "Located on the sunny south coast of Kandarin",
            ],
        )
        .await?;
        mes(cx, &["Pick a chapter to read"])?;
        delay(cx, 3).await?;
        let chapter: i32 = multi_player_strs(
            cx,
            player,
            &[
                "Ardougne city of shopping",
                "Ardougne city of history",
                "Ardougne city of fun",
                "The area surrounding Ardougne",
                "I don't want to read this rubbish",
            ],
        )
        .await?;
        if chapter == 0 {
            mes(cx, &["Ardougne city of shopping"])?;
            delay(cx, 3).await?;
            mes(cx, &["Come sample the delights of the Ardougne market"])?;
            delay(cx, 3).await?;
            mes(cx, &["The biggest in the known world"])?;
            delay(cx, 3).await?;
            mes(cx, &["From spices to silk"])?;
            delay(cx, 3).await?;
            mes(cx, &["There is something here for everyone"])?;
            delay(cx, 3).await?;
            mes(cx, &["Other popular shops in the area include Zeneshas the armourer"])?;
            delay(cx, 3).await?;
            mes(cx, &["And the adventurers supply store"])?;
            delay(cx, 3).await?;
        } else if chapter == 1 {
            mes(cx, &["Ardougne, city of history"])?;
            delay(cx, 3).await?;
            mes(cx, &["Ardougne is an important historical city"])?;
            delay(cx, 3).await?;
            mes(cx, &["One historic building is the magnificent Handelmort mansion"])?;
            delay(cx, 3).await?;
            mes(cx, &["Currently owned by Lord Franis Bradley Handelmort"])?;
            delay(cx, 3).await?;
            mes(cx, &["Ardougne castle in the east side of the city"])?;
            delay(cx, 3).await?;
            mes(cx, &["Is now open to the public"])?;
            delay(cx, 3).await?;
            mes(cx, &["and members of the holy order of ardougne paladins"])?;
            delay(cx, 3).await?;
            mes(cx, &["Still wander the streets"])?;
            delay(cx, 3).await?;
        } else if chapter == 2 {
            mes(cx, &["Ardougne city of fun"])?;
            delay(cx, 3).await?;
            mes(cx, &["If you're looking for entertainment in Ardougne"])?;
            delay(cx, 3).await?;
            mes(cx, &["Why not pay a visit to Ardougne city zoo"])?;
            delay(cx, 3).await?;
            mes(cx, &["Or relax for a drink in the flying horse inn"])?;
            delay(cx, 3).await?;
            mes(cx, &["Or slaughter rats in Ardougne sewers"])?;
            delay(cx, 3).await?;
        } else if chapter == 3 {
            mes(cx, &["The area surrounding Ardougne"])?;
            delay(cx, 3).await?;
            mes(cx, &["If you want to go further afield"])?;
            delay(cx, 3).await?;
            mes(cx, &["Why not have a look at the pillars of Zanash"])?;
            delay(cx, 3).await?;
            mes(cx, &["The mysterious marble pillars west of the city"])?;
            delay(cx, 3).await?;
            mes(cx, &["Or the town of Brimhaven, on exotic Karamja"])?;
            delay(cx, 3).await?;
            mes(cx, &["Is only a short boat ride away"])?;
            delay(cx, 3).await?;
            mes(cx, &["Ships leaving regularily from Ardougne harbour"])?;
            delay(cx, 3).await?;
        } else if chapter == 4 {
            say(cx, Some(player), None, &["I don't want to read this rubbish"]).await?;
        }
        Ok(())
    }
    pub async fn handle_messenger_pigeons(&self, cx: &Cx, player: Player) -> Result<()> {
        /* Biohazard quest */
        player.message(cx, Some("you open the cage"))?;
        if (player.get_cache(cx)?.has_key(cx, Some("bird_feed"))?
            || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::BIOHAZARD)? == 3))
            && nn(&player.get_location(cx)?)?.in_bounds(cx, 617, 582, 622, 590)?
        {
            mes(cx, &["the pigeons fly towards the watch tower"])?;
            delay(cx, 3).await?;
            mes(cx, &["they begin pecking at the bird feed"])?;
            delay(cx, 3).await?;
            mes(cx, &["the mourners are frantically trying to scare the pigeons away"])?;
            delay(cx, 3).await?;
            // The pigeons may be gone by the end of the wait, a deliberate deviation (design §2, U179).
            if !ifheld(cx, player, ItemId::MESSENGER_PIGEONS.id(), 1)? {
                return Ok(());
            }
            if player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::BIOHAZARD)? == 2 {
                player.update_quest_stage(cx, fastrsc_content_api::api::constants::quests::BIOHAZARD, 3)?;
            }
            if player.get_cache(cx)?.has_key(cx, Some("bird_feed"))? {
                player.get_cache(cx)?.remove(cx, Some("bird_feed"))?;
            }
            let _ = player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::MESSENGER_PIGEONS.id())?))?;
            let _ = player
                .get_carried_items(cx)?
                .get_inventory(cx)?
                .add(cx, Some(Item::new(cx, ItemId::PIGEON_CAGE.id())?))?;
        } else {
            player.message(cx, Some("the pigeons don't want to leave"))?;
        }
        Ok(())
    }
    pub async fn handle_jangerberries(&self, cx: &Cx, player: Player) -> Result<()> {
        mes(cx, &["You eat the Jangerberries"])?;
        delay(cx, 3).await?;
        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::JANGERBERRIES.id())?))? == ((-1) as i64)
        {
            return Ok(());
        }
        addstat(cx, player, skill::attack(cx)?.id(cx)?, 2, 0)?;
        substat(cx, player, skill::defense(cx)?.id(cx)?, 1, 0)?;
        addstat(cx, player, skill::strength(cx)?.id(cx)?, 1, 0)?;
        healstat(cx, player, skill::hits(cx)?.id(cx)?, 2, 0)?;
        healstat(cx, player, skill::prayer(cx)?.id(cx)?, 1, 0)?;
        player.message(cx, Some("They taste very bitter"))?;
        Ok(())
    }
    pub fn handle_shantay_disclaimer(&self, cx: &Cx, player: Player) -> Result<()> {
        action_sender::send_box(cx, Some(player), &"@red@*** Shantay Disclaimer***% %@gre@The Desert is a VERY Dangerous place.% %@red@Do not enter if you're scared of dying.% %@gre@Beware of high temperatures, sand storms, and slavers% %@red@No responsibility is taken by Shantay% %@gre@If anything bad happens to you under any circumstances.".to_string(), true)?;
        Ok(())
    }
    pub async fn handle_technical_plans(&self, cx: &Cx, player: Player) -> Result<()> {
        mes(cx, &["The plans look very technical!"])?;
        delay(cx, 3).await?;
        mes(cx, &["But you can see that this item will require "])?;
        delay(cx, 3).await?;
        mes(cx, &["a bronze bar and at least 10 feathers."])?;
        delay(cx, 3).await?;
        Ok(())
    }
    pub async fn handle_ana_in_a_barrel(&self, cx: &Cx, player: Player) -> Result<()> {
        mes(cx, &["Ana looks pretty angry, she starts shouting at you."])?;
        delay(cx, 3).await?;
        mes(cx, &["@gre@Ana: Get me out of here!"])?;
        delay(cx, 3).await?;
        mes(cx, &["@gre@Ana: Do you hear me!"])?;
        delay(cx, 3).await?;
        mes(cx, &["@gre@Ana: Get me out of here I say!"])?;
        delay(cx, 3).await?;
        Ok(())
    }
    pub async fn handle_randass_journal(&self, cx: &Cx, player: Player) -> Result<()> {
        mes(cx, &["the journal is old and worn"])?;
        delay(cx, 3).await?;
        player.message(cx, Some("it reads..."))?;
        action_sender::send_box(cx, Some(player), &"@red@I came to cleanse these mountain passes of the dark forces%@red@that dwell here, I knew my journey would be treacherous.% %@red@I have deposited Spheres of Light in some of the tunnels%@red@These spheres are a beacon of safety for all who come.%@red@I still feel iban relentlessly tugging at my weak soul.% %@red@The spheres were created by Saradominist mages.%@red@When held they boost faith and courage%@red@bringing out any innate goodness to ones heart%@red@illuminating the dark caverns with the light of saradomin%@red@bringing fear and pain to all who embrace the dark side.% %@red@My men are still repelled by 'ibans well', it seems as if%@red@there pure hearts bar them from entering%@red@ibans realm%@red@my turn has come, I dare not admit it to my loyal men%@red@But I fear for my soul".to_string(), true)?;
        Ok(())
    }
    pub async fn handle_a_doll_of_iban(&self, cx: &Cx, player: Player) -> Result<()> {
        mes(cx, &["you carefully search the doll"])?;
        delay(cx, 3).await?;
        if player.get_cache(cx)?.has_key(cx, Some("poison_on_doll"))? {
            mes(cx, &["Blood has been smeared onto the doll"])?;
            delay(cx, 3).await?;
        }
        if player.get_cache(cx)?.has_key(cx, Some("cons_on_doll"))? {
            mes(cx, &["Crushed bones have been smeared onto the doll"])?;
            delay(cx, 3).await?;
        }
        if player.get_cache(cx)?.has_key(cx, Some("ash_on_doll"))? {
            mes(cx, &["Burnt ash has been smeared onto the doll"])?;
            delay(cx, 3).await?;
        }
        if player.get_cache(cx)?.has_key(cx, Some("shadow_on_doll"))? {
            mes(cx, &["A dark liquid has been poured over the doll"])?;
            delay(cx, 3).await?;
        }
        player.message(cx, Some("the doll is made from old wood and cloth"))?;
        delay(cx, 4).await?;
        Ok(())
    }
    pub async fn handle_staff_of_iban(&self, cx: &Cx, player: Player) -> Result<()> {
        mes(cx, &["the staff is broken"])?;
        delay(cx, 3).await?;
        mes(cx, &["you must have a dark mage repair it"])?;
        delay(cx, 3).await?;
        player.message(cx, Some("before it can be used"))?;
        delay(cx, 4).await?;
        Ok(())
    }
    pub async fn handle_nightshade(&self, cx: &Cx, player: Player) -> Result<()> {
        if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, ItemId::NIGHTSHADE.id())?))? == ((-1) as i64) {
            return Ok(());
        }
        player.message(cx, Some("You eat the nightshade..."))?;
        say(cx, Some(player), None, &["Ahhhh! what have I done !"]).await?;
        player.damage(
            cx,
            (((get_current_level(cx, Some(player), skill::hits(cx)?.id(cx)?)? as f64) * 0.166666666) + 14.0) as i32,
        )?;
        player.message(cx, Some("The nightshade was highly poisonous"))?;
        Ok(())
    }
    pub async fn handle_shaman_robe(&self, cx: &Cx, player: Player) -> Result<()> {
        if (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? == 8)
            || (player.get_quest_stage(cx, fastrsc_content_api::api::constants::quests::WATCHTOWER)? == 9)
        {
            player.message(cx, Some("You search the robe"))?;
            if player.get_carried_items(cx)?.has_catalog_id(cx, ItemId::POWERING_CRYSTAL3.id(), None)? {
                mes(cx, &["You find nothing"])?;
                delay(cx, 3).await?;
            } else if nn(&player.get_bank(cx)?)?.has_item_id(cx, ItemId::POWERING_CRYSTAL3.id())? {
                say(cx, Some(player), None, &["I already have this in my bank"]).await?;
            } else {
                mes(cx, &["You find a crystal wrapped in the folds of the material"])?;
                delay(cx, 3).await?;
                give(cx, Some(player), ItemId::POWERING_CRYSTAL3.id(), 1)?;
            }
        } else {
            mes(cx, &["You search the robe"])?;
            delay(cx, 3).await?;
            mes(cx, &["You find nothing"])?;
            delay(cx, 3).await?;
        }
        Ok(())
    }
    pub fn handle_book_of_experimental_chemistry(&self, cx: &Cx, player: Player) -> Result<()> {
        action_sender::send_box(cx, Some(player), &"Volatile chemicals - Notes on experimental chemistry. % %In order to ease the mining Process, my colleagues and I decided we needed something stronger than picks to delve under the digsite. As I already had an intermediate knowledge of herblaw, I experimented on certain chemicals, and invented a compound of tremendous power, which, if subjected to a spark would literally explode. We used vials of this compound with great results, as it enabled us to reach further than ever before. Here is what I have left of the compound's recipe: % %1 measure of ammonium nitrate powder,% 1 measure of nitroglycerin,% 1 measure of ground charcoal.% 1 measure of ?% Unfortunately the last ingredient was not written down, but we understand that a certain root grows around these parts that was used to very good effect...".to_string(), true)?;
        Ok(())
    }
    pub async fn handle_level_one_certificate(&self, cx: &Cx, player: Player) -> Result<()> {
        say(
            cx,
            Some(player),
            None,
            &["It says:", "The holder of this certificate has passed the level 1 exam in earth sciences"],
        )
        .await?;
        Ok(())
    }
    pub async fn handle_level_two_certificate(&self, cx: &Cx, player: Player) -> Result<()> {
        say(
            cx,
            Some(player),
            None,
            &["It says:", "The holder of this certificate has passed the level 2 exam in earth sciences"],
        )
        .await?;
        Ok(())
    }
    pub async fn handle_level_three_certificate(&self, cx: &Cx, player: Player) -> Result<()> {
        say(
            cx,
            Some(player),
            None,
            &["It says:", "The holder of this certificate has passed the level 3 exam in earth sciences"],
        )
        .await?;
        Ok(())
    }
    pub async fn handle_digsite_scroll(&self, cx: &Cx, player: Player) -> Result<()> {
        say(
            cx,
            Some(player),
            None,
            &[
                "It says 'I give permission for the bearer to use the mineshafts on site",
                "Signed Terrance Balando, Archaeological expert, City of Varrock",
            ],
        )
        .await?;
        Ok(())
    }
    pub async fn handle_stone_tablet(&self, cx: &Cx, player: Player) -> Result<()> {
        say(cx, Some(player), None, &["It says:", "Tremble mortal, before the altar of our dread lord zaros"]).await?;
        Ok(())
    }
    pub fn handle_nulodions_notes(&self, cx: &Cx, player: Player) -> Result<()> {
        player.message(cx, Some("the note reads...."))?;
        action_sender::send_box(cx, Some(player), &"Ammo for the dwarf multi cannon must be made from steel bars% %The bars must be heated in a furnace and used with the cannon ball mould.% %Due to the cannon ball's extreame weight only so many can be carried before one must rest".to_string(), true)?;
        Ok(())
    }
    pub fn handle_dwarf_smithy_note(&self, cx: &Cx, player: Player) -> Result<()> {
        player.message(cx, Some("the note reads...."))?;
        action_sender::send_box(cx, Some(player), &"How to obtain the Dragon Scale Mail% %Required Items:% %500 Dragon Metal Chains% 150 Chipped Dragon Scales% %Dragon metal chains can be smithed(req 90) from dragon metal bars (one bar -> 50 chains)% Speak to the dwarven smithy for details to obtain dragon bars% %Chipped dragon scales are crafted(req 90, chisel) from King Black Dragon scales% %One all items are prepared, seek out Wayne in Falador".to_string(), true)?;
        Ok(())
    }
    pub async fn handle_old_journal(&self, cx: &Cx, player: Player) -> Result<()> {
        mes(cx, &["the journal is old and covered in dust"])?;
        delay(cx, 3).await?;
        mes(cx, &["inside are several chapters..."])?;
        delay(cx, 3).await?;
        let chapter: i32 =
            multi_player_strs(cx, player, &["intro", "iban", "the ressurection", "the four elements"]).await?;
        let mut offset: i32 = 0;
        if chapter == 0 {
            self.read_journal_chapter(cx, player, 0).await?;
        } else if chapter == 1 {
            self.read_journal_chapter(cx, player, 1).await?;
        } else if chapter == 2 {
            self.read_journal_chapter(cx, player, 2).await?;
        } else if chapter == 3 {
            mes(cx, &["you turn to the page titled 'the four elements'"])?;
            delay(cx, 3).await?;
            mes(cx, &["there are four more chapters"])?;
            delay(cx, 3).await?;
            offset = multi_player_strs(cx, player, &["flesh", "blood", "shadow", "conscience"]).await?;
            if (offset >= 0) && (offset <= 3) {
                self.read_journal_chapter(cx, player, offset + 3).await?;
            }
        }
        Ok(())
    }
    pub async fn read_journal_chapter(&self, cx: &Cx, player: Player, chapter: i32) -> Result<()> {
        if chapter == 0 {
            player.message(cx, Some("you turn to the page titled 'intro'"))?;
            action_sender::send_box(cx, Some(player), &"% %@red@Gather round, all ye followers of the dark arts.% %@red@Read carefully the words that I hereby inscribe,% %@red@as I detail the heady the brew that is responsible for my @red@% %@red@greatest creation yet. @red@I am Kardia, the most wretched % %@red@witch in all the land,scorned by beauty and the world.% %@red@See what I have created: @red@the most powerful force% %@red@of darkness ever to be seen in human form!".to_string(), true)?;
        } else if chapter == 1 {
            player.message(cx, Some("you turn to the page titled 'iban'"))?;
            action_sender::send_box(cx, Some(player), &"@red@Iban was a Black Knight who had learned to fight under the%@red@great Darkquerius himself. Together they had taken on the @red@might of the White Knights, and the blood of a hundred @red@soldiers had been wiped from Iban's sword.% %@red@In many respects Iban was not so different from the White @red@Knights that he so mercilessly slaughtered: noble and @red@educated@red@ with a taste for the finer things in life. But there @red@was something that made him different: ambition. No, not @red@the simple desire to succeed or lead one's fellow @red@man. @red@This was an ambition that hungered for something beyond @red@the @red@mortal @red@realm".to_string(), true)?;
            let cont: i32 = multi_player_strs(cx, player, &["continue reading", "close book"]).await?;
            if cont == 0 {
                action_sender::send_box(cx, Some(player), &"%@red@..that was almost godlike in its insatiability.% %@red@But therein lay the essence of his darkness. @red@At its most @red@base level, Iban's fundamental impulse@red@ was a desire to @red@control the hearts and minds of his fellow man.@red@ To take @red@them beyond the @red@pale of mere allegiance,@red@ and corrupt @red@them into a pure force for evil.% %@red@ This was the fantasy that chased him in his dreams. A @red@whole legion of soul-less beings, their minds demented @red@from the sheer power that he had channelled through to @red@them.%@red@But dreams was all they ever were.@red@ As a mere mortal- @red@heroic though he was- this @red@was an ambition that Iban was @red@unable to achieve. Meeting his demise in the White @red@Knights' now @red@famous Dawn Ascent, Iban died with the @red@bitter taste of @red@failure in his mouth. Little did he know that @red@his death was only the beginning.".to_string(), true)?;
            }
        } else if chapter == 2 {
            player.message(cx, Some("you turn to the page titled 'the ressurection'"))?;
            action_sender::send_box(cx, Some(player), &"% %@red@I knew of Iban's life, though of course we had never met.% %@red@And @red@using the power of my dark arts, I vowed @red@to % %@red@resurrect this @red@once great warrior. I would raise @red@him again,% %@red@to fulfill @red@the @red@promise of his human life: to be a% %@red@Master of the Undead.".to_string(), true)?;
        } else if chapter == 3 {
            player.message(cx, Some("you turn to the page titled 'flesh'"))?;
            action_sender::send_box(cx, Some(player), &"@red@Ibans Flesh% %@red@Taking a small doll to represent Iban, I smeared my effigy % %@red@with the four crucial elements that constitute a life.% %@red@Rooting around the desolate battlefield, I had been able to% %@red@steal a piece of Iban's cold flesh.% %@red@Now clasping some in my own hand, I smeared it over% %@red@my miniature idol, all the while chanting Iban's name.".to_string(), true)?;
        } else if chapter == 4 {
            player.message(cx, Some("you turn to the page titled 'blood'"))?;
            action_sender::send_box(cx, Some(player), &"@red@Ibans Blood% %@red@I also needed some blood. By now, Iban's body was just a% %@red@hardened vessel-his life blood had literally drained from % %@red@him. But these caverns are home to the giant spider,% %@red@a venomous creature that is known to feed on human % %@red@blood.  Killing one of these spiders, I wiped my carved doll % %@red@in its blood.".to_string(), true)?;
        } else if chapter == 5 {
            player.message(cx, Some("you turn to the page titled 'shadow'"))?;
            action_sender::send_box(cx, Some(player), &"@red@Ibans Shadow% %@red@Then came the hard part: recreating the parts of a man @red@that cannot be seen or touched: those intangible things @red@that are life itself. Using all the mystical force that I could @red@muster, I performed the ancient ritual of Incantia, a spell @red@so powerful that it nearly stole the life from my frail and @red@withered body. Opening my eyes again, I saw the three @red@demons that had been summoned. Standing in a triangle, @red@their energy @red@was focused on the doll. These demons @red@would be the keepers of @red@Iban's shadow. Black as night, @red@their shared spirit @red@would follow his undead body like an @red@angel of death.".to_string(), true)?;
        } else if chapter == 6 {
            player.message(cx, Some("you turn to the page titled 'conscience'"))?;
            action_sender::send_box(cx, Some(player), &"@red@Ibans conscience% %@red@Finally, I had to construct that most unique thing, the one @red@element which seperates man from every other beast- his @red@conscience. A zombie does not need a mind: his is a @red@mindless destruction, borne of simple bloodlust. But for all @red@of Iban's life, he himself choose to take the evil path- @red@driven by such a monstrous ambition. This is what gave @red@him such potential- potential that I would now harness to @red@the fullest.".to_string(), true)?;
        }
        if (chapter >= 3) && (chapter <= 6) {
            mes(cx, &["there are four more chapters"])?;
            delay(cx, 3).await?;
            let chapter_opt: i32 = multi_player_strs(cx, player, &["flesh", "blood", "shadow", "conscience"]).await?;
            if chapter_opt >= 0 {
                Box::pin(self.read_journal_chapter(cx, player, chapter_opt + 3)).await?;
            }
        }
        Ok(())
    }
}
impl OpInvTrigger for InvAction {
    fn block_op_inv(&self, cx: &Cx, player: Player, inv_index: i32, item: Item, command: String) -> Result<bool> {
        return Ok(in_array_object_objects(
            cx,
            Obj::from(item.get_catalog_id(cx)?),
            &[
                Obj::from(ItemId::BARCRAWL_CARD.id()),
                Obj::from(ItemId::INSTRUCTION_MANUAL.id()),
                Obj::from(ItemId::DIARY.id()),
                Obj::from(ItemId::DRY_STICKS.id()),
                Obj::from(ItemId::SCRUFFY_NOTE.id()),
                Obj::from(ItemId::MAGIC_SCROLL.id()),
                Obj::from(ItemId::TOURIST_GUIDE.id()),
                Obj::from(ItemId::TREE_GNOME_TRANSLATION.id()),
                Obj::from(ItemId::WAR_SHIP.id()),
                Obj::from(ItemId::GLOUGHS_JOURNAL.id()),
                Obj::from(ItemId::INVOICE.id()),
                Obj::from(ItemId::GLOUGHS_NOTES.id()),
                Obj::from(ItemId::MESSENGER_PIGEONS.id()),
                Obj::from(ItemId::JANGERBERRIES.id()),
                Obj::from(ItemId::A_FREE_SHANTAY_DISCLAIMER.id()),
                Obj::from(ItemId::TECHNICAL_PLANS.id()),
                Obj::from(ItemId::ANA_IN_A_BARREL.id()),
                Obj::from(ItemId::RANDASS_JOURNAL.id()),
                Obj::from(ItemId::A_DOLL_OF_IBAN.id()),
                Obj::from(ItemId::STAFF_OF_IBAN_BROKEN.id()),
                Obj::from(ItemId::NIGHTSHADE.id()),
                Obj::from(ItemId::SHAMAN_ROBE.id()),
                Obj::from(ItemId::SPELL_SCROLL.id()),
                Obj::from(ItemId::BOOK_OF_EXPERIMENTAL_CHEMISTRY.id()),
                Obj::from(ItemId::LEVEL_1_CERTIFICATE.id()),
                Obj::from(ItemId::LEVEL_2_CERTIFICATE.id()),
                Obj::from(ItemId::LEVEL_3_CERTIFICATE.id()),
                Obj::from(ItemId::DIGSITE_SCROLL.id()),
                Obj::from(ItemId::ASTROLOGY_BOOK.id()),
                Obj::from(ItemId::STONE_TABLET.id()),
                Obj::from(ItemId::OYSTER.id()),
                Obj::from(ItemId::SCRUMPLED_PIECE_OF_PAPER.id()),
                Obj::from(ItemId::NULODIONS_NOTES.id()),
                Obj::from(ItemId::OLD_JOURNAL.id()),
                Obj::from(ItemId::BURNTPIE.id()),
                Obj::from(ItemId::BURNT_STEW.id()),
                Obj::from(ItemId::BURNT_CURRY.id()),
                Obj::from(ItemId::BLESSED_GOLDEN_BOWL_WITH_PLAIN_WATER.id()),
                Obj::from(ItemId::GOLDEN_BOWL_WITH_PLAIN_WATER.id()),
                Obj::from(ItemId::SPADE.id()),
            ],
        )?);
    }
    fn on_op_inv<'a>(
        &'a self,
        cx: &'a Cx,
        player: Player,
        inv_index: i32,
        item: Item,
        command: String,
    ) -> ScriptFuture<'a, ()> {
        Box::pin(async move {
            let id: i32 = item.get_catalog_id(cx)?;
            if id == ItemId::OYSTER.id() {
                self.handle_oyster(cx, player, id)?;
            } else if id == ItemId::SCRUMPLED_PIECE_OF_PAPER.id() {
                self.handle_scrumpled_piece_of_paper(cx, player)?;
            } else if id == ItemId::ASTROLOGY_BOOK.id() {
                self.handle_astrology_book(cx, player)?;
            } else if id == ItemId::BARCRAWL_CARD.id() {
                self.handle_barcrawl_card(cx, player).await?;
            } else if id == ItemId::INSTRUCTION_MANUAL.id() {
                self.handle_instruction_manual(cx, player).await?;
            } else if id == ItemId::TREE_GNOME_TRANSLATION.id() {
                self.handle_tree_gnome_translation(cx, player).await?;
            } else if id == ItemId::GLOUGHS_JOURNAL.id() {
                self.handle_gloughs_journal(cx, player).await?;
            } else if id == ItemId::INVOICE.id() {
                self.handle_invoice(cx, player).await?;
            } else if id == ItemId::GLOUGHS_NOTES.id() {
                self.handle_gloughs_notes(cx, player).await?;
            } else if id == ItemId::WAR_SHIP.id() {
                self.handle_war_ship(cx, player).await?;
            } else if id == ItemId::DIARY.id() {
                self.handle_diary(cx, player).await?;
            } else if id == ItemId::DRY_STICKS.id() {
                self.handle_dry_sticks(cx, player).await?;
            } else if id == ItemId::SCRUFFY_NOTE.id() {
                self.handle_scruffy_note(cx, player).await?;
            } else if id == ItemId::MAGIC_SCROLL.id() {
                self.handle_magic_scroll(cx, player).await?;
            } else if id == ItemId::SPELL_SCROLL.id() {
                self.handle_spell_scroll(cx, player).await?;
            } else if id == ItemId::TOURIST_GUIDE.id() {
                self.handle_tourist_guide(cx, player).await?;
            } else if id == ItemId::MESSENGER_PIGEONS.id() {
                self.handle_messenger_pigeons(cx, player).await?;
            } else if id == ItemId::JANGERBERRIES.id() {
                self.handle_jangerberries(cx, player).await?;
            } else if id == ItemId::A_FREE_SHANTAY_DISCLAIMER.id() {
                self.handle_shantay_disclaimer(cx, player)?;
            } else if id == ItemId::TECHNICAL_PLANS.id() {
                self.handle_technical_plans(cx, player).await?;
            } else if id == ItemId::ANA_IN_A_BARREL.id() {
                self.handle_ana_in_a_barrel(cx, player).await?;
            } else if id == ItemId::RANDASS_JOURNAL.id() {
                self.handle_randass_journal(cx, player).await?;
            } else if id == ItemId::A_DOLL_OF_IBAN.id() {
                self.handle_a_doll_of_iban(cx, player).await?;
            } else if id == ItemId::STAFF_OF_IBAN_BROKEN.id() {
                self.handle_staff_of_iban(cx, player).await?;
            } else if id == ItemId::NIGHTSHADE.id() {
                self.handle_nightshade(cx, player).await?;
            } else if id == ItemId::SHAMAN_ROBE.id() {
                self.handle_shaman_robe(cx, player).await?;
            } else if id == ItemId::BOOK_OF_EXPERIMENTAL_CHEMISTRY.id() {
                self.handle_book_of_experimental_chemistry(cx, player)?;
            } else if id == ItemId::LEVEL_1_CERTIFICATE.id() {
                self.handle_level_one_certificate(cx, player).await?;
            } else if id == ItemId::LEVEL_2_CERTIFICATE.id() {
                self.handle_level_two_certificate(cx, player).await?;
            } else if id == ItemId::LEVEL_3_CERTIFICATE.id() {
                self.handle_level_three_certificate(cx, player).await?;
            } else if id == ItemId::DIGSITE_SCROLL.id() {
                self.handle_digsite_scroll(cx, player).await?;
            } else if id == ItemId::STONE_TABLET.id() {
                self.handle_stone_tablet(cx, player).await?;
            } else if id == ItemId::NULODIONS_NOTES.id() {
                self.handle_nulodions_notes(cx, player)?;
            } else if id == ItemId::OLD_JOURNAL.id() {
                self.handle_old_journal(cx, player).await?;
            } else if (id == ItemId::BURNTPIE.id()) && fastrsc_java::string::equals_ignore_case(&command, "empty dish")
            {
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                player.message(cx, Some("you remove the burnt pie from the pie dish"))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::PIE_DISH.id())?))?;
            } else if (id == ItemId::BURNT_STEW.id()) && fastrsc_java::string::equals_ignore_case(&command, "empty") {
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                player.message(cx, Some("you remove the burnt stew from the bowl"))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::BOWL.id())?))?;
            } else if (id == ItemId::BURNT_CURRY.id()) && fastrsc_java::string::equals_ignore_case(&command, "empty") {
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                player.message(cx, Some("you remove the burnt curry from the bowl"))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::BOWL.id())?))?;
            } else if (id == ItemId::BLESSED_GOLDEN_BOWL_WITH_PLAIN_WATER.id())
                && fastrsc_java::string::equals_ignore_case(&command, "empty")
            {
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                player.message(cx, Some("You empty the plain water out of the Blessed Golden Bowl."))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::BLESSED_GOLDEN_BOWL.id())?))?;
            } else if (id == ItemId::GOLDEN_BOWL_WITH_PLAIN_WATER.id())
                && fastrsc_java::string::equals_ignore_case(&command, "empty")
            {
                if player.get_carried_items(cx)?.remove(cx, Some(Item::new(cx, item.get_catalog_id(cx)?)?))?
                    == ((-1) as i64)
                {
                    return Ok(());
                }
                player.message(cx, Some("You empty the plain water out of the Golden Bowl."))?;
                let _ = player
                    .get_carried_items(cx)?
                    .get_inventory(cx)?
                    .add(cx, Some(Item::new(cx, ItemId::GOLDEN_BOWL.id())?))?;
            } else if id == ItemId::SPADE.id() {
                // nothing - no action/message was triggered with spade's dig option
            }
            Ok(())
        })
    }
}
