import com.aposbot.Constants;
import com.aposbot.StandardCloseHandler;
import com.aposbot.handler.CameraHandler;

import java.awt.*;
import java.awt.event.ActionEvent;
import java.awt.event.ActionListener;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.text.DecimalFormat;
import java.util.List;
import java.util.*;

import static java.lang.System.currentTimeMillis;

public final class Bob_PreAttackFighter extends Script
	implements ActionListener {

	private final DecimalFormat iformat = new DecimalFormat("#,##0");
	private final int[] start_xp = new int[SKILL.length];
	private long start_time;
	private long menu_tick;
	private long bank_tick;
	private long move_tick;

	private int[] banked_count = new int[0];
	private boolean[] has_banked = new boolean[0];
	private boolean access_bank;

	private static final int SKILL_HITS = 3;

	private static final int MELEE = 0;
	private static final int RANGED = 1;

	private static final String[] NPC_LOC_FILES = {"NpcLocs.json", "NpcLocsDiscontinued.json"};
	private static final long TICK_MS = 640L;
	/* give up waiting on a banker's menu or the bank window after this long (about 8s) */
	private static final int MENU_TIMEOUT_TICKS = 13;
	/* NPCs within 15 tiles are sent to us; stay inside that */
	private static final int VIEW_TILES = 13;
	/* a despawn this close is a death, not an NPC wandering out of view */
	private static final int DEATH_TILES = 12;
	/* spawn timers are drawn for spawns this close */
	private static final int LABEL_TILES = 20;

	/* the client's trig table: 1024 steps to a turn, sin then cos, scaled by 2^15 */
	private static final int[] SIN = new int[2048];

	static {
		for (int i = 0; i < 1024; i++) {
			SIN[i] = (int) (Math.sin(i * 0.00613592315D) * 32768.0D);
			SIN[i + 1024] = (int) (Math.cos(i * 0.00613592315D) * 32768.0D);
		}
	}

	private Frame frame;
	private TextField tf_indexes;
	private TextField tf_eat;
	private TextField tf_range;
	private TextField tf_pickup;
	private TextField tf_sleep;
	private TextField tf_food;
	private TextField tf_food_amount;
	private Choice ch_fm;
	private Choice ch_spell;
	private Checkbox cb_bones;
	private Checkbox cb_bank;

	private int[] item_ids = new int[0];
	private int[] food_ids = new int[0];
	private int eat_at;
	private int sleep_at;
	private int range;
	private int food_amount;

	private final Extension ex;
	private final PathWalker pw;
	private PathWalker.Location bank;
	private boolean pw_init;

	private int paint_max_y;

	private static final class Target {
		final int index, id, x, y, min_x, min_y, max_x, max_y;
		final long respawn_ticks;
		final String name;
		/* earliest tick it can be up again; 0 means it may be up right now */
		long pop;
		/* no path to its spawn tile: fight it when seen, never camp it */
		boolean unreachable;

		Target(int index, Map<?, ?> loc, Map<?, ?> def) {
			this.index = index;
			id = num(loc, "id");
			x = num(loc.get("start"), "X");
			y = num(loc.get("start"), "Y");
			min_x = num(loc.get("min"), "X");
			min_y = num(loc.get("min"), "Y");
			max_x = num(loc.get("max"), "X");
			max_y = num(loc.get("max"), "Y");
			name = (String) def.get("name");
			respawn_ticks = (num(def, "respawnTime") * 1000L + TICK_MS - 1) / TICK_MS;
		}
	}

	private Target[] targets = new Target[0];
	private Target camp;
	private boolean chasing;
	private long tick;
	private long pre_attack_tick = -1L;
	private boolean ranging, was_ranging;
	private int ranged_target = -1;
	private long ranged_tick;

	private long next_action;

	public Bob_PreAttackFighter(Extension ex) {
		super(ex);
		this.ex = ex;
		pw = new PathWalker(ex);
	}

	public static void main(String[] argv) {
		new Bob_PreAttackFighter(null).init(null);
	}

	@Override
	public void init(String params) {
		pw_init = false;
		start_time = menu_tick = bank_tick = -1L;
		camp = null;
		chasing = false;
		if (frame == null) {
			ch_fm = new Choice();
			int len = FIGHTMODES.length;
			for (int i = 0; i < len; ++i) {
				ch_fm.add(FIGHTMODES[i]);
			}
			try {
				ch_fm.select(getFightMode());
			} catch (NullPointerException e) {
			}

			ch_spell = new Choice();
			ch_spell.add("Melee");
			ch_spell.add("Ranged");
			len = SPELL.length;
			for (int i = 0; i < len; ++i) {
				ch_spell.add(SPELL[i]);
			}

			Panel pInput = new Panel();
			pInput.setLayout(new GridLayout(0, 2, 0, 2));

			pInput.add(new Label("NPC server indexes (1,2,3...):"));
			pInput.add(tf_indexes = new TextField());

			pInput.add(new Label("Combat style:"));
			pInput.add(ch_fm);

			pInput.add(new Label("Item ids (1,2,3...):"));
			pInput.add(tf_pickup = new TextField());

			pInput.add(new Label("Loot range from spawns:"));
			pInput.add(tf_range = new TextField("10"));

			pInput.add(new Label("Food ids (1,2,3...):"));
			pInput.add(tf_food = new TextField("546,373"));

			pInput.add(new Label("Food amount:"));
			pInput.add(tf_food_amount = new TextField("0"));

			pInput.add(new Label("Eat at HP level:"));
			pInput.add(tf_eat = new TextField("10"));

			pInput.add(new Label("Spell/combat type:"));
			pInput.add(ch_spell);

			pInput.add(new Label("Sleep at fatigue %:"));
			pInput.add(tf_sleep = new TextField("95"));

			Panel cbPanel = new Panel();
			cbPanel.setLayout(new GridLayout(0, 1));
			cbPanel.add(cb_bones = new Checkbox("Bury bones"));
			cbPanel.add(cb_bank = new Checkbox("Bank"));
			cbPanel.add(new Label("Fights the NPCs at those server indexes, and attacks the one it heads for", Label.CENTER));
			cbPanel.add(new Label("every tick, so it lands the tick it respawns (melee and ranged).", Label.CENTER));
			cbPanel.add(new Label("When no food is specified, it will bank on full inventory.", Label.CENTER));
			cbPanel.add(new Label("When food is specified, it will bank when out of food.", Label.CENTER));
			cbPanel.add(new Label("Food will be eaten to make room for loot.", Label.CENTER));
			cbPanel.add(new Label("Supported banking locations include most above-ground spots.", Label.CENTER));
			cbPanel.add(new Label("There are currently problems banking where we have to cross", Label.CENTER));
			cbPanel.add(new Label("gates with walls that extend the area of the map.", Label.CENTER));

			Panel buttonPanel = new Panel();
			Button ok = new Button("OK");
			ok.addActionListener(this);
			buttonPanel.add(ok);
			Button cancel = new Button("Cancel");
			cancel.addActionListener(this);
			buttonPanel.add(cancel);

			frame = new Frame(getClass().getSimpleName());
			frame.setIconImages(Constants.ICONS);
			frame.addWindowListener(
				new StandardCloseHandler(frame, StandardCloseHandler.HIDE)
			);
			frame.add(pInput, BorderLayout.NORTH);
			frame.add(cbPanel, BorderLayout.CENTER);
			frame.add(buttonPanel, BorderLayout.SOUTH);
			frame.setResizable(false);
			frame.pack();
		}
		frame.setLocationRelativeTo(null);
		frame.toFront();
		frame.requestFocus();
		frame.setVisible(true);
	}

	@Override
	public int main() {
		if (start_time == -1L) {
			ingame_init();
		}
		observe();
		pre_attack();
		if (tick >= next_action) {
			next_action = tick + perform_actions();
		}
		return 0;
	}

	private int perform_actions() {
		chasing = false;
		was_ranging = ranging;
		ranging = false;
		int ideal_fm = ch_fm.getSelectedIndex();
		if (getFightMode() != ideal_fm) {
			setFightMode(ideal_fm);
			return 1;
		}
		if (isBanking() && cb_bank.getState()) {
			return banking();
		}
		if (bank_tick != -1L) {
			if (tick > bank_tick + MENU_TIMEOUT_TICKS) {
				bank_tick = -1L;
			}
			return 1;
		}
		if (isQuestMenu() && cb_bank.getState()) {
			answer(0);
			menu_tick = -1L;
			bank_tick = tick;
			return 1;
		}
		if (menu_tick != -1L) {
			if (tick > menu_tick + MENU_TIMEOUT_TICKS) {
				menu_tick = -1L;
			}
			return 1;
		}
		if (inCombat()) {
			return in_combat();
		}
		if (getFatigue() >= sleep_at) {
			useSleepingBag();
			return 1;
		}
		if (getCurrentLevel(SKILL_HITS) <= eat_at) {
			int food = getInventoryIndex(food_ids);
			if (food != -1) {
				useItem(food);
				pw.resetWait();
				return 1;
			}
			System.out.println("Out of food!");
			if (food_amount == 0) {
				System.out.println("Not withdrawing it!");
				return 1;
			}
		}
		if (pw_init) {
			if (pw.walkPath()) return 0;
		}
		if (access_bank) {
			int[] banker = getNpcByIdNotTalk(BANKERS);
			if (banker[0] != -1) {
				talkToNpc(banker[0]);
				menu_tick = tick;
			}
			return 1;
		}
		if (cb_bones.getState()) {
			int count = getInventoryCount();
			for (int i = 0; i < count; i++) {
				if (getItemCommand(i).toLowerCase(Locale.ENGLISH).equals("bury")) {
					useItem(i);
					return 1;
				}
			}
		}
		if (cb_bank.getState()) {
			if (food_amount > 0) {
				if (getInventoryIndex(food_ids) == -1) {
					return go_bank();
				}
			} else if (getInventoryCount() == MAX_INV_SIZE) {
				return go_bank();
			}
		}
		if (move_tick != -1L && tick >= move_tick) {
			move_tick = -1L;
			step_aside();
			return 1;
		}
		int wait = take_items();
		if (wait != -1) {
			return wait;
		}
		return attack();
	}

	private void ingame_init() {
		start_time = currentTimeMillis();
		for (int i = 0; i < start_xp.length; ++i) {
			start_xp[i] = getXpForLevel(i);
		}
		Arrays.fill(has_banked, false);
		bank_tick = menu_tick = move_tick = -1L;
		if (cb_bank.getState()) {
			pw.init(null);
			pw_init = true;
			bank = targets.length > 0 ?
				pw.getNearestBank(targets[0].x, targets[0].y) :
				pw.getNearestBank(getX(), getY());
			if (bank == null) {
				System.out.println("ERROR: No usable bank found!");
				start_time = -1L;
				stopScript();
				return;
			}
			System.out.println("Nearest bank: " + bank.name);
		}
		access_bank = false;
	}

	private int go_bank() {
		PathWalker.Path p = pw.calcPath(bank.x, bank.y);
		if (p == null) {
			System.out.println("No path to " + bank.name);
			return 1;
		}
		access_bank = true;
		pw.setPath(p);
		return 0;
	}

	private int banking() {
		bank_tick = -1L;
		for (int i = 0; i < item_ids.length; ++i) {
			int count = getInventoryCount(item_ids[i]);
			if (count > 0) {
				if (!has_banked[i]) {
					banked_count[i] += count;
					has_banked[i] = true;
				}
				deposit(item_ids[i], count);
				return 1;
			}
		}
		int food_in_inv = getInventoryCount(food_ids);
		int food_to_withdraw = food_amount - food_in_inv;
		if (food_to_withdraw > 0) {
			for (int i = 0; i < food_ids.length; ++i) {
				int bank_count = bankCount(food_ids[i]);
				if (bank_count <= 1) {
					continue;
				}
				int w = food_to_withdraw;
				if (w >= bank_count) {
					w = bank_count - 1;
				}
				if (w > 0) {
					withdraw(food_ids[i], w);
					return 1;
				}
			}
			System.out.println("Out of food");
			setAutoLogin(false);
			stopScript();
			return 0;
		} else if (food_to_withdraw < 0) {
			int food = getInventoryIndex(food_ids);
			int id = getInventoryId(food);
			int count = getInventoryCount(id);
			int deposit = food_to_withdraw;
			if (deposit > count) {
				deposit = count;
			}
			deposit(id, count);
			return 1;
		}
		Arrays.fill(has_banked, false);
		access_bank = false;
		closeBank();
		return 1;
	}

	private int in_combat() {
		pw.resetWait();
		int type = ch_spell.getSelectedIndex();
		if (type == RANGED || getCurrentLevel(SKILL_HITS) <= eat_at) {
			walkTo(getX(), getY());
			return 1;
		}
		if (type > RANGED) return attack();
		return 1;
	}

	private int take_items() {
		int[] item = get_reachable_item(item_ids);
		if (item[0] == -1) {
			return -1;
		}
		if (getInventoryCount() == MAX_INV_SIZE &&
			(!isItemStackableId(item[0]) ||
				getInventoryIndex(item[0]) == -1)) {
			int food = getInventoryIndex(food_ids);
			if (food != -1) {
				useItem(food);
				return 1;
			}
			return -1;
		}
		if (distanceTo(item[1], item[2]) > 5) {
			walkTo(item[1], item[2]);
			return 1;
		}
		pickupItem(item[0], item[1], item[2]);
		return 1;
	}

	private int attack() {
		int sp_type = ch_spell.getSelectedIndex();
		if (sp_type != MELEE) {
			int[] npc = get_target_npc(false);
			if (npc[0] != -1) {
				if (sp_type == RANGED) {
					int local = local_index(ranged_target);
					if (local == -1) local = npc[0];
					int index = getNpcServerIndex(local);
					if (!was_ranging || index != ranged_target || tick >= ranged_tick + 3) {
						attackNpc(local);
						ranged_target = index;
						ranged_tick = tick;
					}
					ranging = true;
					return 1;
				} else {
					int spell = sp_type - 2;
					if (canCastSpell(spell)) {
						mageNpc(npc[0], spell);
					} else {
						System.out.println("Can't cast spell!");
						stopScript();
						setAutoLogin(false);
					}
					return 3;
				}
			}
		} else {
			int[] npc = get_target_npc(true);
			if (npc[0] != -1) {
				if (distanceTo(npc[1], npc[2]) > 5) {
					walkTo(npc[1], npc[2]);
					return 1;
				}
				attackNpc(npc[0]);
				return 1;
			}
		}
		return inCombat() ? 0 : camp();
	}

	private int camp() {
		Target best = null;
		long best_wait = Long.MAX_VALUE;
		for (Target t : targets) {
			if (t.unreachable) continue;
			if (local_index(t.index) != -1) continue;
			long wait = Math.max(tiles(t.x, t.y), t.pop - tick);
			if (t == camp) wait -= 2;
			if (wait < best_wait) {
				best = t;
				best_wait = wait;
			}
		}
		camp = best;
		if (camp == null) {
			return 1;
		}
		chasing = true;
		if (getX() == camp.x && getY() == camp.y) {
			return 1;
		}
		if (!walk_to(camp.x, camp.y)) {
			System.out.printf("No path to #%d %s's spawn at %d,%d; only fighting it when seen%n",
				camp.index, camp.name, camp.x, camp.y);
			camp.unreachable = true;
			camp = null;
			chasing = false;
		}
		return 1;
	}

	private boolean walk_to(int x, int y) {
		if (isReachable(x, y)) {
			walkTo(x, y);
			return true;
		}
		if (!pw_init) {
			pw.init(null);
			pw_init = true;
		}
		PathWalker.Path p = pw.calcPath(x, y);
		if (p == null) {
			return false;
		}
		pw.setPath(p);
		return true;
	}

	private void observe() {
		for (Target t : targets) {
			int i = local_index(t.index);
			if (i != -1) {
				t.pop = isNpcInCombat(i) ? tick + t.respawn_ticks : 0L;
			} else if ((t.pop == 0L || tick > t.pop) &&
				(roam_box_in_view(t) || tiles(t.x, t.y) <= 1)) {
				t.pop = tick + t.respawn_ticks;
			}
		}
	}

	private void pre_attack() {
		if (!chasing || tick == pre_attack_tick || inCombat() ||
			ch_spell.getSelectedIndex() > RANGED || local_index(camp.index) != -1) {
			return;
		}
		pre_attack_tick = tick;
		ex.createPacket(Constants.OP_NPC_ATTACK);
		ex.put2(camp.index);
		ex.finishPacket();
	}

	private boolean roam_box_in_view(Target t) {
		return Math.max(Math.abs(getX() - t.min_x), Math.abs(getX() - t.max_x)) <= VIEW_TILES &&
			Math.max(Math.abs(getY() - t.min_y), Math.abs(getY() - t.max_y)) <= VIEW_TILES;
	}

	private int tiles(int x, int y) {
		return Math.max(Math.abs(x - getX()), Math.abs(y - getY()));
	}

	private int local_index(int server_index) {
		int count = countNpcs();
		for (int i = 0; i < count; i++) {
			if (getNpcServerIndex(i) == server_index) return i;
		}
		return -1;
	}

	private Target target_of(int server_index) {
		for (Target t : targets) {
			if (t.index == server_index) return t;
		}
		return null;
	}

	@Override
	public void onPlayerCoord(int x, int y) {
		tick++;
	}

	@Override
	public void onNpcDespawned(Object npc) {
		Target t = target_of(ex.getMobServerIndex(npc));
		if (t == null) return;
		int x = ex.getMobLocalX(npc) + ex.getAreaX();
		int y = ex.getMobLocalY(npc) + ex.getAreaY();
		if (tiles(x, y) <= DEATH_TILES) {
			t.pop = tick + t.respawn_ticks;
		}
	}

	private int[] get_reachable_item(int... ids) {
		int[] item = new int[]{
			-1, -1, -1
		};
		int count = getGroundItemCount();
		int max_dist = Integer.MAX_VALUE;
		for (int i = 0; i < count; i++) {
			int id = getGroundItemId(i);
			if (inArray(ids, id)) {
				int x = getItemX(i);
				int y = getItemY(i);
				if (!isReachable(x, y)) continue;
				if (!near_a_spawn(x, y)) {
					continue;
				}
				int dist = distanceTo(x, y, getX(), getY());
				if (dist < max_dist) {
					item[0] = id;
					item[1] = x;
					item[2] = y;
					max_dist = dist;
				}
			}
		}
		return item;
	}

	private boolean near_a_spawn(int x, int y) {
		for (Target t : targets) {
			if (x >= t.min_x - range && x <= t.max_x + range &&
				y >= t.min_y - range && y <= t.max_y + range) return true;
		}
		return false;
	}

	private int[] get_target_npc(boolean melee) {
		int[] npc = new int[]{
			-1, -1, -1
		};
		int max_dist = Integer.MAX_VALUE;
		int count = countNpcs();
		for (int i = 0; i < count; i++) {
			if (target_of(getNpcServerIndex(i)) == null) continue;
			if (melee && isNpcInCombat(i)) continue;
			int x = getNpcX(i);
			int y = getNpcY(i);
			if (melee && !isReachable(x, y)) continue;
			int dist = distanceTo(x, y, getX(), getY());
			if (dist < max_dist) {
				npc[0] = i;
				npc[1] = x;
				npc[2] = y;
				max_dist = dist;
			}
		}
		return npc;
	}

	private void step_aside() {
		for (int dx = -1; dx <= 1; dx++) {
			for (int dy = -1; dy <= 1; dy++) {
				if ((dx != 0 || dy != 0) && isReachable(getX() + dx, getY() + dy)) {
					walkTo(getX() + dx, getY() + dy);
					return;
				}
			}
		}
	}

	private static Target[] load_targets(String text) throws IOException {
		List<Object> locs = new ArrayList<>();
		for (String file : NPC_LOC_FILES) {
			locs.addAll((List<?>) json(Constants.PATH_ASSET.resolve("npc").resolve(file)).get("npclocs"));
		}
		Map<Integer, Map<?, ?>> defs = new HashMap<>();
		for (Object def : (List<?>) json(Constants.PATH_ASSET.resolve("npc").resolve("NpcDefs.json")).get("npcs")) {
			defs.put(num(def, "id"), (Map<?, ?>) def);
		}
		String[] array = text.split(",");
		Target[] result = new Target[array.length];
		for (int i = 0; i < array.length; i++) {
			int index = Integer.parseInt(array[i].trim());
			if (index < 0 || index >= locs.size()) {
				throw new IllegalArgumentException("no spawn with server index " + index);
			}
			Map<?, ?> loc = (Map<?, ?>) locs.get(index);
			result[i] = new Target(index, loc, defs.get(num(loc, "id")));
		}
		return result;
	}

	private static Map<?, ?> json(Path path) throws IOException {
		return (Map<?, ?>) new Json(new String(Files.readAllBytes(path), StandardCharsets.UTF_8)).value();
	}

	private static int num(Object map, String key) {
		return ((Number) ((Map<?, ?>) map).get(key)).intValue();
	}

	/* Just enough JSON for the server's defs files. */
	private static final class Json {
		private final String s;
		private int p;

		Json(String s) {
			this.s = s;
		}

		Object value() {
			ws();
			char c = s.charAt(p);
			if (c == '{') {
				p++;
				Map<String, Object> map = new HashMap<>();
				ws();
				if (s.charAt(p) == '}') {
					p++;
					return map;
				}
				do {
					ws();
					String key = string();
					ws();
					expect(':');
					map.put(key, value());
					ws();
				} while (s.charAt(p++) == ',');
				if (s.charAt(p - 1) != '}') throw error();
				return map;
			}
			if (c == '[') {
				p++;
				List<Object> list = new ArrayList<>();
				ws();
				if (s.charAt(p) == ']') {
					p++;
					return list;
				}
				do {
					list.add(value());
					ws();
				} while (s.charAt(p++) == ',');
				if (s.charAt(p - 1) != ']') throw error();
				return list;
			}
			if (c == '"') {
				return string();
			}
			int start = p;
			while (p < s.length() && ",:]} \t\r\n".indexOf(s.charAt(p)) == -1) p++;
			String word = s.substring(start, p);
			if (word.equals("true")) return Boolean.TRUE;
			if (word.equals("false")) return Boolean.FALSE;
			if (word.equals("null")) return null;
			try {
				return Double.parseDouble(word);
			} catch (NumberFormatException e) {
				throw error();
			}
		}

		private String string() {
			expect('"');
			StringBuilder sb = new StringBuilder();
			for (char c; (c = s.charAt(p++)) != '"'; ) {
				if (c != '\\') {
					sb.append(c);
					continue;
				}
				c = s.charAt(p++);
				switch (c) {
					case 'n': sb.append('\n'); break;
					case 't': sb.append('\t'); break;
					case 'r': sb.append('\r'); break;
					case 'b': sb.append('\b'); break;
					case 'f': sb.append('\f'); break;
					case 'u':
						sb.append((char) Integer.parseInt(s.substring(p, p + 4), 16));
						p += 4;
						break;
					default: sb.append(c);
				}
			}
			return sb.toString();
		}

		private void ws() {
			while (p < s.length() && Character.isWhitespace(s.charAt(p))) p++;
		}

		private void expect(char c) {
			if (s.charAt(p++) != c) throw error();
		}

		private IllegalArgumentException error() {
			return new IllegalArgumentException("bad JSON at offset " + p);
		}
	}

	@Override
	public void actionPerformed(ActionEvent event) {
		if (event.getActionCommand().equals("OK")) {
			try {
				String[] array = tf_pickup.getText().trim().split(",");
				int array_sz = array.length;
				item_ids = new int[array_sz];
				banked_count = new int[array_sz];
				has_banked = new boolean[array_sz];
				for (int i = 0; i < array_sz; i++) {
					item_ids[i] = Integer.parseInt(array[i]);
				}
				System.out.println("Items: " +
					Arrays.toString(item_ids));
			} catch (Throwable t) {
				System.out.println("Couldn't parse item ids");
				item_ids = new int[0];
			}
			try {
				String[] array = tf_food.getText().trim().split(",");
				int array_sz = array.length;
				food_ids = new int[array_sz];
				for (int i = 0; i < array_sz; i++) {
					food_ids[i] = Integer.parseInt(array[i]);
				}
				System.out.println("Food: " +
					Arrays.toString(food_ids));
			} catch (Throwable t) {
				System.out.println("Couldn't parse food ids");
				food_ids = new int[0];
			}
			try {
				eat_at = Integer.parseInt(tf_eat.getText().trim());
			} catch (Throwable t) {
				System.out.println("Couldn't parse eat at value");
			}
			try {
				range = Integer.parseInt(tf_range.getText().trim());
			} catch (Throwable t) {
				System.out.println("Couldn't parse range value");
			}
			try {
				sleep_at = Integer.parseInt(tf_sleep.getText().trim());
			} catch (Throwable t) {
				System.out.println("Couldn't parse sleep value");
			}
			try {
				food_amount = Integer.parseInt(tf_food_amount.getText().trim());
			} catch (Throwable t) {
				System.out.println("Couldn't parse food amount");
			}
			try {
				targets = load_targets(tf_indexes.getText().trim());
			} catch (Throwable t) {
				System.out.println("Couldn't load the NPCs at those server indexes: " + t);
				return;
			}
			for (Target t : targets) {
				System.out.printf("#%d %s (npc %d) spawns at %d,%d, respawns in %ds%n",
					t.index, t.name, t.id, t.x, t.y, secs(t.respawn_ticks));
			}
		}
		frame.setVisible(false);
	}

	@Override
	public void onServerMessage(String str) {
		str = str.toLowerCase(Locale.ENGLISH);
		if (str.contains("out of ammo")) {
			stopScript();
		} else if (str.contains("busy")) {
			menu_tick = -1L;
		} else if (str.contains("standing")) {
			move_tick = tick + 1;
		} else if (str.contains("before you can cast another spell")) {
			next_action = tick + 1;
		}
	}

	@Override
	public void paint() {
		if (start_time == -1L) {
			return;
		}
		paint_spawn_timers();
		int x = (512 / 2) - 50;
		int y = 60;
		drawBoxAlphaFill(x - 8, y - 18, 300, paint_max_y - y, 120, 0x0);
		drawString("Bazinga! Fighter", x, y, 2, 0xFFD900);
		y += 15;
		drawString("Runtime: " + get_time_since(start_time),
			x, y, 2, 0xFFFFFF);
		y += 15;
		if (camp != null && !inCombat()) {
			long secs = secs(camp.pop - tick);
			String status = pre_attack_tick != -1L && pre_attack_tick >= tick - 1 ? "Pre-attacking" :
				getX() == camp.x && getY() == camp.y ? "Holding" : "Going to";
			drawString(String.format("%s %s #%d (%d,%d), up in %ds",
					status, camp.name, camp.index, camp.x, camp.y, secs),
				x, y, 2, 0xFFFFFF);
			y += 15;
		}
		for (int i = 0; i < start_xp.length; ++i) {
			int gained = getXpForLevel(i) - start_xp[i];
			if (gained == 0) continue;
			drawString(String.format("%s XP gained: %s (%s/h)",
					SKILL[i], iformat.format(gained), per_hour(gained)),
				x, y, 2, 0xFFFFFF);
			y += 15;
		}
		for (int i = 0; i < item_ids.length; ++i) {
			if (banked_count[i] == 0) continue;
			drawString(String.format("%s banked: %s (%s/h)",
					getItemNameId(item_ids[i]),
					iformat.format(banked_count[i]),
					per_hour(banked_count[i])),
				x, y, 2, 0xFFFFFF);
			y += 15;
		}
		paint_max_y = y + 15;
	}

	private void paint_spawn_timers() {
		for (Target t : targets) {
			if (tiles(t.x, t.y) > LABEL_TILES || local_index(t.index) != -1) continue;
			int[] p = tile_to_screen(t.x, t.y);
			if (p == null) continue;
			String label;
			int colour;
			if (t.pop == 0L) {
				label = "?";
				colour = 0xA0A0A0;
			} else {
				long secs = secs(t.pop - tick);
				label = secs + "s";
				colour = secs <= 3 ? 0x00FF00 : 0xFFFF00;
			}
			drawString(label, p[0] - label.length() * 3, p[1], 1, colour);
		}
	}

	private int[] tile_to_screen(int tile_x, int tile_y) {
		int look_x = CameraHandler.lookAtX + CameraHandler.rotationY;
		int look_z = CameraHandler.lookAtY + ex.getCameraNSOffset();
		int pitch = 912;
		int yaw = (CameraHandler.rotation * 4) & 1023;
		int ox = 0, oy, oz = CameraHandler.zoom * 2;
		int s = SIN[pitch], c = SIN[pitch + 1024], t;
		t = -oz * s >> 15;
		oz = oz * c >> 15;
		oy = t;
		if (yaw != 0) {
			s = SIN[yaw];
			c = SIN[yaw + 1024];
			t = oz * s >> 15;
			oz = oz * c >> 15;
			ox = t;
		}
		int px = (tile_x - ex.getAreaX()) * 128 + 64;
		int pz = (tile_y - ex.getAreaY()) * 128 + 64;
		int dx = px - (look_x - ox);
		int dy = -ex.Hh.f(px, pz, 105) - (-ex.Hh.f(look_x, look_z, 105) - oy);
		int dz = pz - (look_z - oz);
		int view_yaw = (1024 - yaw) & 1023;
		if (view_yaw != 0) {
			s = SIN[view_yaw];
			c = SIN[view_yaw + 1024];
			t = dz * s + dx * c >> 15;
			dz = dz * c - dx * s >> 15;
			dx = t;
		}
		int view_pitch = (1024 - pitch) & 1023;
		s = SIN[view_pitch];
		c = SIN[view_pitch + 1024];
		t = dy * c - dz * s >> 15;
		dz = dy * s + dz * c >> 15;
		dy = t;
		if (dz < 50) return null;
		int shift = ex.Ek.R;
		int view_w = ex.getGameWidth(), view_h = ex.getGameHeight() - 12;
		int sx = view_w / 2 + (dx << shift) / dz;
		int sy = view_h / 2 + (dy << shift) / dz;
		if (sx < 0 || sx >= view_w || sy < 0 || sy >= view_h) return null;
		return new int[]{sx, sy};
	}

	private static long secs(long ticks) {
		return (Math.max(0L, ticks) * TICK_MS + 999) / 1000;
	}

	private String per_hour(int count) {
		double amount, secs;

		if (count == 0) return "0";
		amount = count * 60.0 * 60.0;
		secs = (currentTimeMillis() - start_time) / 1000.0;
		return iformat.format(amount / secs);
	}

	private static String get_time_since(long t) {
		long millis = (currentTimeMillis() - t) / 1000;
		long second = millis % 60;
		long minute = (millis / 60) % 60;
		long hour = (millis / (60 * 60)) % 24;
		long day = (millis / (60 * 60 * 24));

		if (day > 0L) {
			return String.format("%02d days, %02d hrs, %02d mins",
				day, hour, minute);
		}
		if (hour > 0L) {
			return String.format("%02d hours, %02d mins, %02d secs",
				hour, minute, second);
		}
		if (minute > 0L) {
			return String.format("%02d minutes, %02d seconds",
				minute, second);
		}
		return String.format("%02d seconds", second);
	}
}
