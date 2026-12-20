// What work costs, a case a tick, in turn: each charge (api.ts's units) and each cap's fault, at its code.

let turn = 0;
let kept: number[] = [];
let keptText = "";
const nums = [1, 2, 3];

/** `n` doublings of `t`. */
function doubled(t: string, n: number): string {
  let i = 0;
  while (i < n) {
    t = t + t;
    i += 1;
  }
  return t;
}

/** A list of `2^n` zeros. */
function zeros(n: number): number[] {
  let a = [0];
  let i = 0;
  while (i < n) {
    a = [...a, ...a];
    i += 1;
  }
  return a;
}

/** A list of `2^n` logs. */
function logs(n: number): Items {
  let a: Items = [ItemId.LOGS];
  let i = 0;
  while (i < n) {
    a = [...a, ...a];
    i += 1;
  }
  return a;
}

/** A list of itself `n` deep, each level twice over: `2^n` paths to its one leaf. */
function shared(leaf: Action, n: number): Action {
  let a: Action = [leaf];
  let i = 0;
  while (i < n) {
    a = [a, a];
    i += 1;
  }
  return a;
}

const defs = logs(9);

function warned(): Action {
  if (defs) return done(WARNING);
  return idle();
}

export function onTick(): Action {
  const k = turn % 27;
  turn += 1;
  switch (k) {
    case 0:
      // Past the longest text.
      return doubled("ab", 16).length > 0 ? done() : idle();
    case 1:
      // Past the longest list.
      return zeros(15).length > 0 ? done() : idle();
    case 2: {
      // Nested past the deepest.
      let a: number[][] = [];
      let i = 0;
      while (i < 70) {
        a = [a];
        i += 1;
      }
      return done();
    }
    case 3:
      // Past what a bot keeps, a list.
      kept = zeros(12);
      return done();
    case 4:
      // Past what a bot keeps, a text.
      keptText = doubled("abcd", 13);
      return done();
    case 5:
      // Kept within it, then dropped.
      kept = zeros(8);
      keptText = doubled("ab", 6);
      return done();
    case 6:
      kept = [];
      keptText = "";
      return done();
    case 7:
      // A shared list written out: each path an item.
      return `${shared(done(), 40)}`.length > 0 ? done() : idle();
    case 8:
      // A shared list kept.
      kept = shared(done(), 40);
      return done();
    case 9:
      // A shared list returned: each path flattened.
      return shared(idle(), 40);
    case 10:
      // Too much text asked of the game.
      return bot.heardAt(doubled("ab", 8)) !== undefined ? done() : idle();
    case 11:
      // A long fault message, cut.
      return zeros(9);
    case 12:
      // Fractions written.
      return `${[0.1, 1 / 3, 2.5e-300, 1e21, 7, -0.5]}`.length > 0
        ? done()
        : idle();
    case 13: {
      // Long texts compared, searched and measured.
      const t = doubled("é", 11);
      const u = t + "x";
      let n = 0;
      if (t == u) n += 1;
      if (t < u) n += 1;
      if (u.includes(t)) n += 1;
      n += u.indexOf("x") + t.length;
      switch (u) {
        case t:
          n += 1;
          break;
        default:
          n += 2;
      }
      return n > 0 ? done() : idle();
    }
    case 14: {
      // Lists scanned, for a number and for a long text.
      const a = zeros(10);
      const t = doubled("ab", 6);
      const texts = [t + "a", t + "b", t + "c"];
      return a.includes(1) || a.indexOf(1) > 0 || texts.includes(t + "d")
        ? done()
        : idle();
    }
    case 15:
      // A warning that names each def of a list.
      return warned();
    case 16:
      // Lists the game answers, and lists handed to it.
      return bot.inventory.length +
        bot.npcs().length +
        bot.scenery().length +
        bot.count(logs(8)) >
        0
        ? done()
        : idle();
    case 17:
      // Copies of a list, by spreading.
      return [...zeros(10), ...zeros(10), ...nums].length > 0 ? done() : idle();
    case 18:
      // A text of templates' own text.
      return `${doubled("a", 7)}${nums}${doubled("b", 7)}`.length > 0
        ? done()
        : idle();
    case 19:
      // Facts of the game with costs of their own.
      return bot.reachable(bot.x + 3, bot.y) &&
        bot.nearestScenery(SceneryId.TREE_WILLOW) !== undefined
        ? done()
        : idle();
    case 20: {
      // A loop that never ends.
      let x = 0;
      while (x >= 0) x += 1;
      return done();
    }
    case 21:
      // Text grown one by one: each a copy.
      {
        let t = "";
        while (t.length < 100000) t = t + "x";
      }
      return done();
    case 22:
      // A list grown one by one: each a copy.
      {
        let a: number[] = [];
        while (a.length < 100000) a = [...a, 0];
      }
      return done();
    case 23: {
      // Whether NPCs see tiles: a tile, tiles, each filter, a range, tiles that are none.
      const near = bot.npcs();
      const one = bot.seenBy(bot.x + 2, bot.y);
      const tiles: [number, number][] = [
        [bot.x, bot.y],
        [bot.x + 3, bot.y - 2],
        [bot.x - 9, bot.y + 9],
        [0.5, 1],
        [-1, 2],
      ];
      const all = bot.seenBy(tiles);
      const some = bot.seenBy(tiles, { npcIds: NpcId.MAN, range: 4 });
      const these = bot.seenBy(tiles, { npcs: near, npcIds: [], range: 0 });
      return one || all.length + some.length + these.length > 0
        ? done()
        : idle();
    }
    case 24: {
      // Many tiles, seen by every NPC in view, past the budget within one answer.
      let tiles: [number, number][] = [[bot.x, bot.y]];
      let i = 0;
      while (i < 11) {
        tiles = [...tiles, ...tiles];
        i += 1;
      }
      return bot.seenBy(tiles).length > 0 ? done() : idle();
    }
    case 25: {
      // A tile's route asked again in the tick, then a second tile's: the host's fault, kept plan or not.
      const first = bot.route(bot.x + 5, bot.y);
      const again = bot.route(bot.x + 5, bot.y);
      const second = bot.route(bot.x, bot.y + 5);
      return first && again && second ? done() : idle();
    }
    default:
      return idle();
  }
}
