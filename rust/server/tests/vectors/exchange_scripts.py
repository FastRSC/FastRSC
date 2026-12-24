#!/usr/bin/env python3
"""Writes the scripts tests/vectors/ExchangeVectors.java and tests/exchange.rs run: `exchange_scripts.py <directory>`.

Each script is a run of small worlds. A world's players stand within reach of each other on clients of several
families; its packets are drawn at random, weighted so that trades, duels, bank and shop screens and parties go
through to their end, with what a client never sends among them: items not held, amounts of zero, below zero and at
the int's maximum, slots that are empty, a player trading with itself, with one who ignores it or with an Ironman,
an item gone or a player moved away, busy or logged out halfway.
"""
import random
import sys

INT_MAX = 2147483647
# Coins, arrows and runes; plain items; items a client's item limit may hide; ids past every table.
STACKS = [10, 11, 31, 32, 33, 34, 35, 36, 38, 40, 41, 42, 46, 190, 574, 638]
PLAIN = [0, 1, 4, 6, 12, 13, 16, 28, 62, 70, 75, 81, 87, 93, 104, 117, 132, 150, 151, 166, 168, 171, 196, 220, 373, 400,
         401, 402, 546, 593, 594, 597, 795, 1263, 1278, 1288]
ODD = [-1, 1289, 1290, 1400, 1500, 2000, 2135, 5000, 100000]
# The client families: custom, 235 and the retro ones.
VERSIONS = [10009, 10009, 235, 235, 40, 203, 201, 198, 177, 140, 115, 69, 38]
# Worn items: weapons, shields, helmets, bodies, legs, gloves, boots, capes, amulets, a bow, arrows and bolts (which
# stack), items with a requirement, and some nobody wears.
WEAR = [0, 1, 2, 4, 5, 6, 7, 8, 9, 11, 15, 16, 17, 62, 76, 81, 104, 117, 183, 188, 190, 235, 308, 401, 1278, 10, 132]
NAMES = ["alice", "bob", "carol", "dave", "eve", "fred"]
AMOUNTS = [1, 1, 1, 2, 3, 5, 10, 50, 100, 1000, 65535, 65536, 0, -1, INT_MAX, INT_MAX - 1]


class World:
    def __init__(self, r, out, conf, overrides=(), players=4, versions=None, limit=None):
        self.r, self.out, self.n = r, out, players
        out.append(" ".join(["world", conf, *overrides]))
        self.held = [[] for _ in range(players)]
        for k in range(players):
            version = versions[k % len(versions)] if versions else r.choice(VERSIONS)
            x, y = 120 + k % 2, 648 + k // 2
            out.append(f"player {k} {NAMES[k]} {version} {x} {y} {limit or r.choice([10000, 10000, 1289, 600])}")

    def give(self, k, count):
        r = self.r
        for _ in range(count):
            if r.random() < 0.45:
                item, amount = r.choice(STACKS), r.choice([1, 5, 100, 5000, 100000, INT_MAX, INT_MAX - 5])
            else:
                item, amount = r.choice(PLAIN), 1
            noted = "n" if r.random() < 0.08 else "-"
            if len(self.held[k]) < 30:
                self.held[k].append((item, amount, noted))
                self.out.append(f"inv {k} {item} {amount} {noted} -")

    def wear(self, k, count):
        """Items put on: in the equipment tab where the world has one, else wielded in the inventory."""
        r = self.r
        for item in r.sample(WEAR, count):
            amount = r.choice([1, 20, 5000]) if item in (11, 190) else 1
            if len(self.held[k]) < 30:
                self.held[k].append((item, amount, "-"))
                self.out.append(f"wear {k} {item} {amount}")

    def offer(self, k):
        """Items of an offer packet: mostly held, some not."""
        r, each = self.r, []
        for _ in range(r.choice([0, 1, 1, 1, 2, 2, 3, 5, 12, 13])):
            if self.held[k] and r.random() < 0.8:
                item, amount, noted = r.choice(self.held[k])
                amount = r.choice([amount, amount, 1, max(1, amount // 2), min(INT_MAX, amount + 1), r.choice(AMOUNTS)])
                if r.random() < 0.06:
                    noted = "n" if noted == "-" else "-"
            else:
                item, amount, noted = r.choice(STACKS + PLAIN + ODD), r.choice(AMOUNTS), r.choice("--n")
            each.append(f"{item},{amount},{noted}")
        return each

    def target(self, k):
        r = self.r
        return r.choice([j for j in range(self.n) if j != k] * 6 + [k, -1, self.n, 7])

    def upset(self, k):
        """What changes under an exchange."""
        r, out = self.r, self.out
        what = r.randrange(9)
        if what == 0:
            out.append(f"place {k} {r.choice([120, 121, 125, 140])} {r.choice([648, 649, 655])}")
        elif what == 1:
            out.append(f"set {k} busy {r.choice('01')}")
        elif what == 2 and self.held[k]:
            at = r.randrange(len(self.held[k]))
            del self.held[k][at]
            out.append(f"invdel {k} {at}")
        elif what == 3:
            self.give(k, r.choice([1, 3, 28]))
        elif what == 4:
            out.append(f"set {k} privacy {r.choice([3, 4])} {r.choice([0, 1, 2])}")
        elif what == 5:
            out.append(f"set {k} ignore {r.choice([j for j in range(self.n) if j != k])}")
        elif what == 6:
            out.append(f"set {k} friend {r.choice([j for j in range(self.n) if j != k])}")
        elif what == 7:
            out.append(f"set {k} iron {r.choice([0, 1, 2, 3])}")
        else:
            out.append(f"set {k} banking {r.choice('01')}")


def deal(w, a, b, kind):
    """A trade or a duel between a and b taken to its end, with now and then something in its way."""
    r, out = w.r, w.out
    zero = " 0 0 0 0" if kind == "duel" else " 0"

    def held(k):
        each = []
        for item, amount, noted in r.sample(w.held[k], min(len(w.held[k]), r.choice([0, 1, 2, 4, 12]))):
            each.append(f"{item},{r.choice([amount, amount, 1, max(1, amount // 3)])},{noted}")
        return each

    first, offer, accept, confirm = {
        "trade": ("PLAYER_INIT_TRADE_REQUEST", "PLAYER_ADDED_ITEMS_TO_TRADE_OFFER", "PLAYER_ACCEPTED_INIT_TRADE_REQUEST",
                  "PLAYER_ACCEPTED_TRADE"),
        "duel": ("PLAYER_DUEL", "DUEL_OFFER_ITEM", "DUEL_FIRST_ACCEPTED", "DUEL_SECOND_ACCEPTED"),
    }[kind]
    steps = [f"{kind} {a} {first} {b}{zero}", f"{kind} {b} {first} {a}{zero}", "tick"]
    steps.append(" ".join([f"{kind} {a} {offer} 0{zero}", *held(a)]))
    steps.append(" ".join([f"{kind} {b} {offer} 0{zero}", *held(b)]))
    if kind == "duel" and r.random() < 0.7:
        steps.append(f"duel {r.choice([a, b])} DUEL_FIRST_SETTINGS_CHANGED 0 " + " ".join(r.choice("01") for _ in range(4)))
    steps.append("tick")
    one = " 1" if kind == "trade" else zero
    steps += [f"{kind} {a} {accept} 0{one}", f"{kind} {b} {accept} 0{one}", f"{kind} {a} {confirm} 0{zero}",
              f"{kind} {b} {confirm} 0{zero}"]
    steps.append("tick")
    for step in steps:
        if r.random() < 0.05:
            w.upset(r.choice([a, b]))
        out.append(step)


def trades(r, out, conf, worlds, steps, overrides=()):
    for _ in range(worlds):
        w = World(r, out, conf, overrides, players=r.choice([2, 3, 4]))
        for k in range(w.n):
            w.give(k, r.choice([0, 2, 5, 12, 29]))
        out.append("tick")
        pair = [0, 1]
        for _ in range(steps):
            roll = r.random()
            k = r.choice(pair) if r.random() < 0.85 else r.randrange(w.n)
            other = pair[1 - pair.index(k)] if k in pair else w.target(k)
            if roll < 0.07:
                deal(w, pair[0], pair[1], "trade")
            elif roll < 0.14:
                out.append(f"trade {k} PLAYER_INIT_TRADE_REQUEST {other if r.random() < 0.8 else w.target(k)} 0")
            elif roll < 0.42:
                out.append(" ".join([f"trade {k} PLAYER_ADDED_ITEMS_TO_TRADE_OFFER 0 0", *w.offer(k)]))
            elif roll < 0.60:
                out.append(f"trade {k} PLAYER_ACCEPTED_INIT_TRADE_REQUEST 0 {r.choice([1, 1, 1, 1, 0, 2])}")
            elif roll < 0.76:
                out.append(f"trade {k} PLAYER_ACCEPTED_TRADE 0 0")
            elif roll < 0.80:
                out.append(f"trade {k} PLAYER_DECLINED_TRADE 0 0")
            elif roll < 0.90:
                out.append(f"tick {r.choice([1, 1, 1, 2, 4])}")
            elif roll < 0.96:
                w.upset(r.randrange(w.n))
            elif roll < 0.98:
                pair = r.sample(range(w.n), 2)
            else:
                out.append(f"unregister {r.randrange(w.n)}")
                out.append("tick")
        out.append("tick 2")


def duels(r, out, conf, worlds, steps, overrides=()):
    for _ in range(worlds):
        w = World(r, out, conf, overrides, players=r.choice([2, 3]))
        for k in range(w.n):
            w.give(k, r.choice([0, 2, 5, 12, 29]))
            if r.random() < 0.3:
                out.append(f"set {k} pray {r.randrange(14)} 1")
        out.append("tick")
        pair, fought = [0, 1], False
        for _ in range(steps):
            roll = r.random()
            k = r.choice(pair) if r.random() < 0.9 else r.randrange(w.n)
            other = pair[1 - pair.index(k)] if k in pair else w.target(k)
            zero = "0 0 0 0"
            if roll < 0.05 and not fought:
                deal(w, pair[0], pair[1], "duel")
                fought = True
                break
            elif roll < 0.14:
                out.append(f"duel {k} PLAYER_DUEL {other if r.random() < 0.8 else w.target(k)} {zero}")
            elif roll < 0.34:
                out.append(" ".join([f"duel {k} DUEL_OFFER_ITEM 0 {zero}", *w.offer(k)]))
            elif roll < 0.46:
                rules = " ".join(str(r.choice([0, 0, 1, 1, 2])) for _ in range(4))
                out.append(f"duel {k} DUEL_FIRST_SETTINGS_CHANGED 0 {rules}")
            elif roll < 0.64:
                out.append(f"duel {k} DUEL_FIRST_ACCEPTED 0 {zero}")
            elif roll < 0.80:
                out.append(f"duel {k} DUEL_SECOND_ACCEPTED 0 {zero}")
            elif roll < 0.84:
                out.append(f"duel {k} DUEL_DECLINED 0 {zero}")
            elif roll < 0.92:
                out.append("tick")
            elif roll < 0.97:
                w.upset(r.randrange(w.n))
            elif roll < 0.985:
                out.append(f"trade {k} PLAYER_INIT_TRADE_REQUEST {other} 0")
            else:
                out.append(f"unregister {r.randrange(w.n)}")
                out.append("tick")
        # A fight that began is left a few ticks in: its end is the death's.
        out.append("tick 2")


def worn(r, out, conf, worlds, steps, overrides=()):
    """Trades and duels of players with items on: offers of what is worn, and duels with no weapons."""
    for _ in range(worlds):
        w = World(r, out, conf, overrides, players=r.choice([2, 3]))
        for k in range(w.n):
            w.give(k, r.choice([0, 2, 5, 20]))
            w.wear(k, r.choice([1, 3, 6, 10]))
            if r.random() < 0.3:
                out.append(f"set {k} male {r.choice('01')}")
        out.append("tick")
        zero = "0 0 0 0"
        for _ in range(steps):
            roll, k = r.random(), r.randrange(2)
            if roll < 0.10:
                deal(w, 0, 1, "trade")
            elif roll < 0.30:
                out.append(" ".join([f"trade {k} PLAYER_ADDED_ITEMS_TO_TRADE_OFFER 0 0", *w.offer(k)]))
            elif roll < 0.38:
                out.append(f"trade {k} PLAYER_INIT_TRADE_REQUEST {1 - k} 0")
            elif roll < 0.50:
                out.append(f"trade {k} PLAYER_ACCEPTED_INIT_TRADE_REQUEST 0 1")
            elif roll < 0.60:
                out.append(f"trade {k} PLAYER_ACCEPTED_TRADE 0 0")
            elif roll < 0.64:
                out.append(f"trade {k} PLAYER_DECLINED_TRADE 0 0")
            elif roll < 0.72:
                w.wear(k, 1)
            elif roll < 0.82:
                out.append("tick")
            else:
                w.upset(k)
        out.append(f"trade {r.randrange(2)} PLAYER_DECLINED_TRADE 0 0")
        out.append("tick")
        # The duel: the rules set with no weapons more often than not, each side's offer among what it wears.
        out += [f"duel 0 PLAYER_DUEL 1 {zero}", f"duel 1 PLAYER_DUEL 0 {zero}", "tick"]
        for _ in range(r.choice([2, 5, 9])):
            k, roll = r.randrange(2), r.random()
            if roll < 0.45:
                out.append(" ".join([f"duel {k} DUEL_OFFER_ITEM 0 {zero}", *w.offer(k)]))
            elif roll < 0.80:
                rules = " ".join(r.choice("01") for _ in range(3)) + " " + r.choice("0111")
                out.append(f"duel {k} DUEL_FIRST_SETTINGS_CHANGED 0 {rules}")
            elif roll < 0.90:
                w.wear(k, 1)
            else:
                w.give(k, r.choice([1, 28]))
        out.append("tick")
        out += [f"duel 0 DUEL_FIRST_ACCEPTED 0 {zero}", f"duel 1 DUEL_FIRST_ACCEPTED 0 {zero}"]
        if r.random() < 0.3:
            w.give(r.randrange(2), 28)
        out += [f"duel 0 DUEL_SECOND_ACCEPTED 0 {zero}", f"duel 1 DUEL_SECOND_ACCEPTED 0 {zero}", "tick 2"]


def resale(r, out, conf, worlds, steps, overrides=()):
    """A shop's stock that players sold it, bought by others: before and after the seller's save."""
    for _ in range(worlds):
        w = World(r, out, conf, overrides, players=3, limit=10000)
        stock = r.sample(STACKS + PLAIN, r.choice([1, 4, 8]))
        each = " ".join(f"{i},{r.choice([0, 1, 5, 30])}" for i in stock)
        out.append(f"newshop 1 {r.choice([3000, 12400])} {r.choice([100, 130])} {r.choice([40, 55])} {r.choice([1, 2, 3])} {each}")
        for k in range(w.n):
            w.give(k, r.choice([5, 12, 20]))
            out.append(f"inv {k} 10 {r.choice([300, 100000, INT_MAX - 10])} - -")
            out.append(f"openshop {k} 0")
        out.append("tick")
        sold = []
        for _ in range(steps):
            roll, k = r.random(), r.randrange(w.n)
            if roll < 0.35 and w.held[k]:
                item, amount, _ = r.choice(w.held[k])
                sold.append(item)
                out.append(f"shop {k} SHOP_SELL {item} {r.choice([0, 1, 5])} 0 {r.choice([1, 1, 2, 5, min(amount, 50)])}")
            elif roll < 0.75:
                item = r.choice(sold) if sold and r.random() < 0.85 else r.choice(stock)
                out.append(f"shop {k} SHOP_BUY {item} {r.choice([0, 1, 5, 30])} 0 {r.choice([1, 1, 2, 5, 50, 1000])}")
            elif roll < 0.82:
                out.append("pass")
            elif roll < 0.90:
                out.append(f"committed {k}")
            elif roll < 0.97:
                out.append(f"tick {r.choice([1, 1, 5, 21])}")
            else:
                out.append(f"unregister {k}")
                out.append("tick")
                out.append(f"openshop {r.randrange(w.n)} 0")
        out.append("tick")


def banks(r, out, conf, worlds, steps, overrides=(), wearing=False, opened=False):
    for _ in range(worlds):
        w = World(r, out, conf, overrides, players=2)
        banked = [[] for _ in range(w.n)]
        for k in range(w.n):
            w.give(k, r.choice([0, 5, 12, 29, 30]))
            if wearing:
                w.wear(k, r.choice([0, 2, 5, 11]))
            if wearing or opened:
                out.append(f"set {k} banking 1")
            for _ in range(r.choice([0, 3, 10, 40])):
                item = r.choice(STACKS + PLAIN)
                if item not in banked[k]:
                    banked[k].append(item)
                    out.append(f"banked {k} {item} {r.choice([1, 2, 30, 5000, INT_MAX, INT_MAX - 3])}")
        out.append("tick")
        for _ in range(steps):
            roll, k = r.random(), r.randrange(w.n)
            pool = banked[k] + [i for i, _, _ in w.held[k]] + STACKS + PLAIN
            item = r.choice(pool) if r.random() < 0.93 else r.choice(ODD)
            amount, noted = r.choice(AMOUNTS + [28, 29, 30]), r.choice("---n")
            magic = r.choice([0, 0, 0, 1, 305419896])
            if opened and r.random() < 0.25:
                out.append(f"set {k} banking 1")
            if wearing and roll < 0.30:
                # The presets and the equipment's deposit, in place of the plainest packets.
                slot = r.choice([0, 0, 1, 1, 2, 3, -1])
                if r.random() < 0.6:
                    out.append(f"set {k} banking 1")
                if roll < 0.08:
                    out.append(f"bank {k} BANK_SAVE_PRESET 0 0 - 0 {slot}")
                elif roll < 0.19:
                    out.append(f"bank {k} BANK_LOAD_PRESET 0 0 - 0 {slot}")
                    if r.random() < 0.7:
                        out.append("tick 4")
                elif roll < 0.24:
                    out.append(f"bank {k} BANK_DEPOSIT_ALL_FROM_EQUIPMENT 0 0 - 0 0")
                elif roll < 0.27:
                    w.wear(k, r.choice([1, 3]))
                else:
                    out.append(f"set {k} male {r.choice('01')}")
            elif roll < 0.10:
                out.append(f"showbank {k}")
            elif roll < 0.40:
                out.append(f"bank {k} BANK_WITHDRAW {item} {amount} {noted} {magic} 0")
            elif roll < 0.70:
                out.append(f"bank {k} BANK_DEPOSIT {item} {amount} - {magic} 0")
            elif roll < 0.76:
                out.append(f"bank {k} BANK_DEPOSIT_ALL_FROM_INVENTORY 0 0 - 0 0")
            elif roll < 0.79:
                out.append(f"bank {k} BANK_CLOSE 0 0 - 0 0")
            elif roll < 0.83:
                out.append(f"bank {k} BANK_SAVE_PRESET 0 0 - 0 {r.choice([0, 1, 2, 3, -1])}")
            elif roll < 0.84:
                out.append(f"bank {k} BANK_DEPOSIT_ALL_FROM_EQUIPMENT 0 0 - 0 0")
            elif roll < 0.92:
                out.append(f"tick {r.choice([1, 1, 4])}")
            elif roll < 0.97:
                w.upset(k)
            else:
                out.append(f"set {k} cacheb swap_cert {r.choice('01')}")
        out.append("tick")


def shops(r, out, conf, worlds, steps, overrides=(), opened=False):
    for _ in range(worlds):
        w = World(r, out, conf, overrides, players=r.choice([2, 3]))
        stocks = []
        for _ in range(2):
            stock = r.sample(STACKS + PLAIN, r.choice([1, 4, 8, 20]))
            stocks.append(stock)
            each = " ".join(f"{i},{r.choice([0, 1, 5, 30, 1000, 65535])}" for i in stock)
            general = r.choice("01")
            out.append(f"newshop {general} {r.choice([3000, 12400, 30000])} {r.choice([100, 130, 60])} "
                       f"{r.choice([40, 55, 75, 100])} {r.choice([1, 2, 3, 10])} {each}")
        for k in range(w.n):
            w.give(k, r.choice([0, 5, 12, 29]))
            out.append(f"inv {k} 10 {r.choice([0, 5, 300, 100000, INT_MAX - 10, INT_MAX])} - -")
            if opened:
                out.append(f"openshop {k} {r.randrange(2)}")
        out.append("tick")
        for _ in range(steps):
            roll, k = r.random(), r.randrange(w.n)
            pool = stocks[0] + stocks[1] + [i for i, _, _ in w.held[k]]
            item = r.choice(pool) if r.random() < 0.93 else r.choice(ODD + PLAIN)
            amount = r.choice([1, 1, 1, 2, 5, 10, 50, 1000, 0, -1, 65535, INT_MAX])
            stock, price = r.choice([0, 1, 5, 30, 65535]), r.choice([0, 1, 10, 1000])
            if opened and r.random() < 0.15:
                out.append(f"openshop {k} {r.randrange(2)}")
            if roll < 0.10:
                out.append(f"showshop {k} {r.randrange(2)}")
            elif roll < 0.45:
                out.append(f"shop {k} SHOP_BUY {item} {stock} {price} {amount}")
            elif roll < 0.80:
                out.append(f"shop {k} SHOP_SELL {item} {stock} {price} {amount}")
            elif roll < 0.83:
                out.append(f"shop {k} SHOP_CLOSE 0 0 0 0")
            elif roll < 0.94:
                out.append(f"tick {r.choice([1, 1, 5, 21])}")
            else:
                w.upset(k)
        out.append("tick")


def parties(r, out, conf, worlds, steps, overrides=()):
    for _ in range(worlds):
        w = World(r, out, conf, overrides, players=r.choice([3, 4, 6]))
        out.append("tick")

        def opt(k, value, value2=0, value3=0, target=0, name="~", tag="~", player="~"):
            # The party options are interface 12 of the options packet.
            out.append(f"opt {k} INTERFACE_OPTIONS 12 {value} {value2} {value3} 0 0 ~ {target} 0 0 {name} {tag} {player}")

        for _ in range(steps):
            roll, k = r.random(), r.randrange(w.n)
            other = r.choice(NAMES[:w.n] + ["nobody", "Alice", "bob+x"])
            if roll < 0.06:
                opt(k, 0)
            elif roll < 0.11:
                opt(k, 1)
            elif roll < 0.25:
                opt(k, 2, target=w.target(k), name=r.choice(["~", "Reds", "the+few"]), tag=r.choice(["~", "RD"]))
            elif roll < 0.42:
                opt(k, 3)
            elif roll < 0.47:
                opt(k, 4)
            elif roll < 0.54:
                opt(k, 5, player=other)
            elif roll < 0.62:
                opt(k, 6, value2=r.choice([0, 1, 2, 3, 7, -1]), player=other)
            elif roll < 0.70:
                opt(k, 7, value2=r.choice([0, 1, 2, 3, 4]), value3=r.choice([0, 1, 2, 3]))
            elif roll < 0.74:
                opt(k, 8)
            elif roll < 0.86:
                opt(k, 9, name=r.choice(["~", "Blues"]), tag="~", player=other)
            elif roll < 0.88:
                opt(k, r.choice([10, -1, 99]))
            elif roll < 0.95:
                out.append(f"tick {r.choice([1, 1, 3, 100])}")
            elif roll < 0.99:
                w.upset(k)
            else:
                out.append(f"unregister {k}")
                out.append("tick")
        out.append("tick")


SCRIPTS = {
    "exchange-trades-uranium": (trades, "uranium.conf", 30, 130, ()),
    "exchange-trades-cabbage": (trades, "rsccabbage.conf", 30, 130, ()),
    "exchange-trades-coleslaw": (trades, "rsccoleslaw.conf", 20, 130, ()),
    "exchange-duels-uranium": (duels, "uranium.conf", 70, 80, ()),
    "exchange-duels-cabbage": (duels, "rsccabbage.conf", 70, 80, ()),
    "exchange-banks-uranium": (banks, "uranium.conf", 25, 120, ()),
    "exchange-banks-cabbage": (banks, "rsccabbage.conf", 25, 120, ()),
    "exchange-shops-uranium": (shops, "uranium.conf", 25, 110, ()),
    "exchange-shops-cabbage": (shops, "rsccabbage.conf", 25, 110, ()),
    "exchange-parties-cabbage": (parties, "rsccabbage.conf", 25, 140, ()),
    "exchange-parties-uranium": (parties, "uranium.conf", 6, 60, ()),
}
# Scripts added since, each with a seed of its own so the ones above keep theirs.
LATER = {
    "exchange-worn-uranium": (worn, "uranium.conf", 40, 40, (), 101),
    "exchange-worn-cabbage": (worn, "rsccabbage.conf", 40, 40, (), 102),
    "exchange-worn-coleslaw": (worn, "rsccoleslaw.conf", 15, 40, (), 103),
    "exchange-presets-cabbage": (lambda *a: banks(*a, wearing=True), "rsccabbage.conf", 40, 120, (), 104),
    "exchange-presets-uranium": (lambda *a: banks(*a, wearing=True), "uranium.conf", 10, 120, (), 105),
    "exchange-resale-uranium": (resale, "uranium.conf", 25, 90, (), 106),
    "exchange-resale-cabbage": (resale, "rsccabbage.conf", 25, 90, (), 107),
    "exchange-tellers-uranium": (lambda *a: banks(*a, opened=True), "uranium.conf", 25, 120, (), 108),
    "exchange-tellers-cabbage": (lambda *a: banks(*a, opened=True), "rsccabbage.conf", 25, 120, (), 109),
    "exchange-stores-uranium": (lambda *a: shops(*a, opened=True), "uranium.conf", 25, 110, (), 110),
    "exchange-stores-cabbage": (lambda *a: shops(*a, opened=True), "rsccabbage.conf", 25, 110, (), 111),
}


def main():
    scripts = [(name, *v, i) for i, (name, v) in enumerate(sorted(SCRIPTS.items()))]
    scripts += [(name, *v) for name, v in LATER.items()]
    for name, make, conf, worlds, steps, overrides, i in scripts:
        out = []
        make(random.Random(20261218 + i), out, conf, worlds, steps, overrides)
        with open(f"{sys.argv[1]}/{name}.script", "w") as f:
            f.write("\n".join(out) + "\n")


main()
