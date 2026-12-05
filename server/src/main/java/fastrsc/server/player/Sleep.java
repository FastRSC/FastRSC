package fastrsc.server.player;

import fastrsc.server.event.GameEvent;
import fastrsc.server.model.GameWorld;
import fastrsc.server.model.player.Player;
import fastrsc.server.protocol.Outbound;
import java.nio.file.Path;
import java.util.List;

/**
 * Sleep: the screen and its word ({@code ActionSender.sendEnterSleep}), the fatigue falling while the
 * player sleeps ({@code Player.startSleepEvent}), the answer ({@code SleepHandler}, 45 SLEEPWORD_ENTERED)
 * and waking up ({@code ActionSender.sendWakeUp}). The sleeping bag and the beds that call into it are
 * content ({@code Sleeping}).
 */
public final class Sleep {

    /** {@code OpcodeOut.SEND_SLEEPSCREEN}, {@code SEND_SLEEPWORD_INCORRECT} (PayloadCustomGenerator.java:68, :97). */
    private static final int SLEEPSCREEN = 117;
    private static final int SLEEPWORD_INCORRECT = 194;

    /** The attributes holding the tick the player's last word was sent at, and the event of the word it waits for. */
    private static final String WORD_SENT = "sleepword_sent_tick";
    private static final String WORD_WAITING = "sleepword_waiting";

    private final GameWorld world;
    private final Captcha captcha;
    private final List<Player> players;
    private final int intervalTicks;

    /**
     * @param players the players in the world, in world-list order, for the moderators' warning
     */
    public Sleep(GameWorld world, Path dataRoot, List<Player> players) {
        this(world, dataRoot, players, SleepwordSettings.UPSTREAM);
    }

    /** @param sleepwords how generated sleep words are made, checked and kept */
    public Sleep(GameWorld world, Path dataRoot, List<Player> players, SleepwordSettings sleepwords) {
        this.world = world;
        this.captcha = new Captcha(world, dataRoot, sleepwords);
        this.players = players;
        this.intervalTicks = sleepwords.intervalTicks();
    }

    /**
     * {@code ActionSender.sendEnterSleep} (ActionSender.java:422-427): the player is asleep before the
     * word is drawn, so a draw that runs off the word list leaves it asleep with no screen.
     */
    public void enterSleep(Player p) {
        if (p.sleeping && p.attributes.get(WORD_SENT) instanceof Long sent && world.tick() - sent < intervalTicks) {
            // A sleeping bag or a bed used again in its sleep: the word it has stands, not a new one each tick
            // (D-sleepword-rate). A client asleep shows only the sleep screen, so only a hostile one sends that.
            return;
        }
        p.sleeping = true;
        p.attributes.put(WORD_SENT, world.tick());
        p.out.sendLater(SLEEPSCREEN, captcha.generateLater(p));
    }

    /**
     * A sleeping player whose client knows nothing of its sleep, a bot channel's reattach (docs/bot-transport.md §3.10): the
     * sleep screen again, with a new word. A deliberate deviation (design §2, D-bot-reattach).
     */
    public void resend(Player p) {
        p.attributes.remove(WORD_SENT);
        enterSleep(p);
    }

    /**
     * {@code Player.startSleepEvent} (Player.java:2906-2930): the screen's fatigue starts at the player's
     * and falls each tick, by 42,000 in a bed and 8,400 in a sleeping bag or a crude bed, until it is 0 or
     * the player wakes. Only one such event runs per player: while one runs, a second start only resets
     * the screen's fatigue.
     */
    public void startSleepEvent(Player p, boolean bed) {
        // A DelayedEvent of one game tick (DelayedEvent.java:15-17), ONE_PER_MOB.
        GameEvent e = new GameEvent(p, "Start Sleep Event", GameEvent.Dedup.ONE_PER_MOB, 1) {
            @Override
            protected void run() {
                if (p.removed || p.sleepStateFatigue == 0 || !p.sleeping) {
                    stop();
                    return;
                }
                p.sleepStateFatigue -= bed ? 42000 : 8400;
                if (p.sleepStateFatigue < 0) {
                    p.sleepStateFatigue = 0;
                }
                sendSleepFatigue(p, p.sleepStateFatigue);
            }
        };
        p.sleepStateFatigue = p.fatigue;
        sendSleepFatigue(p, p.sleepStateFatigue);
        world.events.addOrUpdate(e);
    }

    /** The world's sleep words, for content's {@code CaptchaGenerator}. */
    public Captcha captcha() {
        return captcha;
    }

    /**
     * {@code Player.alertQueuedSleepwordCancelledByLogout} (Player.java:1023-1029, UnregisterRequest.java:46): the
     * moderator whose queued word the player still holds is told it logged out.
     */
    public void alertQueuedSleepwordCancelledByLogout(Player p) {
        Captcha.Queue queue = Captcha.queue(p);
        if (queue != null) {
            queue.tellQueuerQuest(p.username + " logged out!!");
        }
    }

    /**
     * {@code SleepHandler.process} (SleepHandler.java:15-112): "-null-" asks for another word; a generated word is
     * never checked (the "asleep" the authentic clients see stands for it) unless {@code sleepword_check_generated}
     * says so, a queued or prerendered one whose name gives it is; a right answer, or an unchecked one, wakes the player. A wrong one is told so and another word
     * comes, a second later per wrong answer so far. A queued word's moderator is told of each answer, and the word
     * leaves the queue at a right one or once more than two were wrong (:65-70, :82-92).
     */
    public void sleepWord(Player p, String entered) {
        if (!p.sleeping) {
            return;
        }
        String sleepWord = entered.trim();
        if (sleepWord.equalsIgnoreCase("-null-")) {
            incrementSleepTries(p);
            guessAgain(p);
            return;
        }
        Captcha.Queue queue = Captcha.queue(p);
        boolean knowCorrectWord = true;
        Captcha.Prerendered current = null;
        if (queue != null) {
            current = queue.queued();
        } else if (captcha.usingPrerendered()) {
            current = captcha.prerendered(p.prerenderedSleepwordIndex);
        } else {
            // A generated word's answer checked, a deliberate deviation (design §2, D-sleepword-check): upstream
            // takes any (SleepHandler.java:46-50).
            knowCorrectWord = captcha.checksGenerated();
        }
        String correctWord;
        if (knowCorrectWord && (captcha.usingPrerendered() || (queue != null && captcha.usingSpecial()))) {
            knowCorrectWord = current.knowTheCorrectWord();
            correctWord = knowCorrectWord ? current.correctWord() : "-null-";
            if (!knowCorrectWord) {
                // SleepHandler.java:59 names the file at the player's drawn index, whatever was queued. On a world
                // with special words only that list is empty and upstream throws there, the player left asleep; the
                // queued file is named and the answer accepted, a deliberate deviation (design §2, U166).
                String file = captcha.usingPrerendered() ? captcha.prerendered(p.prerenderedSleepwordIndex).filename()
                        : current.filename();
                world.gameLog(fastrsc.server.persist.GameLogRow.Table.GENERIC_LOGS, p, null, p.username + " guessed !_" + sleepWord
                        + "_! for filename:: " + file);
            }
        } else {
            correctWord = p.sleepword;
        }
        if (sleepWord.equalsIgnoreCase(correctWord) || !knowCorrectWord) {
            if (queue != null) {
                queue.tellQueuer("@whi@" + p.username + " correctly guessed @cya@" + sleepWord + "@whi@ for sleepword @cya@"
                        + current.filename());
                queue.clearQueued();
            }
            wakeUp(p, true, false);
            p.incorrectSleepTries = 0;
            // The fatigue expert's stage of tutorial island (SleepHandler.java:74-75).
            if (p.cache.get("tutorial") instanceof Integer stage && stage == 85) {
                p.cache.put("tutorial", 86);
            }
            if (!world.config.game().wantFatigue()) {
                handleExpToggle(p);
            }
            return;
        }
        if (queue != null) {
            queue.tellQueuer("@whi@" + p.username + " incorrectly guessed @cya@" + sleepWord + "@whi@ for sleepword @cya@"
                    + current.filename());
            if (p.incorrectSleepTries > 2) {
                queue.clearQueued();
                wakeUp(p, true, false);
                p.incorrectSleepTries = 0;
                return;
            }
        }
        p.send(new Outbound.Built(SLEEPWORD_INCORRECT, new byte[0]));
        incrementSleepTries(p);
        // The moderators' warning and its log row for a wrong answer while no new word waits, not for each answer more
        // while one does, after a wrong answer or a "-null-": upstream's come one a packet (SleepHandler.java:95-100), as fast as a client sends them.
        // A deliberate deviation (design §2, D-sleepword-warnings).
        boolean waiting = p.attributes.get(WORD_WAITING) instanceof GameEvent e && e.running();
        if (p.incorrectSleepTries > 5 && !waiting) {
            if (world.config.game().warnExcessiveCaptchaFailure()) {
                // World.sendModAnnouncement (World.java:746-752).
                String line = "[@cya@SERVER@whi@]: " + p.username + " has failed sleeping captcha " + p.incorrectSleepTries + " times!";
                for (Player other : players) {
                    if (other.isMod()) {
                        Items.message(other, line);
                    }
                }
            }
            world.gameLog(fastrsc.server.persist.GameLogRow.Table.GENERIC_LOGS, p, null, p.username + " has failed sleeping captcha "
                    + p.incorrectSleepTries + " times!");
        }
        guessAgain(p);
    }

    /**
     * {@code ActionSender.sendWakeUp} (ActionSender.java:1854-1866): a refreshed player's fatigue becomes
     * the screen's, a startled one keeps its own; then the screen closes.
     */
    public void wakeUp(Player p, boolean success, boolean silent) {
        if (!silent) {
            if (success) {
                // Player.handleWakeup (Player.java:1669-1672).
                p.fatigue = p.sleepStateFatigue;
                p.send(new Outbound.Fatigue(p.fatigue));
                Items.message(p, "You wake up - feeling refreshed");
            } else {
                Items.message(p, "You are unexpectedly awoken! You still feel tired");
            }
        }
        p.sleeping = false;
        p.send(new Outbound.StopSleep());
    }

    /** {@code Player.incrementSleepTries} (Player.java:1944-1948): counted only on a world with fatigue. */
    private void incrementSleepTries(Player p) {
        if (world.config.game().wantFatigue()) {
            p.incorrectSleepTries++;
        }
    }

    /**
     * The "Guess Sleep Word" event (SleepHandler.java:28-36, :102-109): a new word a second per wrong
     * answer on, a {@code SingleEvent}'s milliseconds as ticks rounded up.
     * <p>
     * One waits at a time, and none comes sooner than {@code sleepword_interval_ticks} after the last word sent. Upstream
     * queues one per answer, as many as come ({@code DelayedEvent}'s duplicates allowed, DelayedEvent.java:11-12), each
     * drawn and encoded as it runs, at once on a world without fatigue, where the tries never count: a word per packet.
     * Answers are still read, each as upstream's, while a word waits: the client takes another before its word comes
     * (mudclient.java:12344-12356). A deliberate deviation (design §2, D-sleepword-rate).
     */
    private void guessAgain(Player p) {
        long ticks = (int) Math.ceil((double) (p.incorrectSleepTries * 1000) / (double) world.gameTick);
        if (p.attributes.get(WORD_SENT) instanceof Long sent) {
            // An event counts down before it runs, so a delay of d runs in the pass d - 1 ticks on, this one's for 1.
            ticks = Math.max(ticks, sent + intervalTicks - world.tick() + 1);
        }
        GameEvent e = new GameEvent(p, "Guess Sleep Word", GameEvent.Dedup.ONE_PER_MOB, ticks) {
            @Override
            protected void run() {
                stop();
                enterSleep(p);
            }
        };
        if (world.events.add(e)) {
            p.attributes.put(WORD_WAITING, e);
        }
    }

    /** {@code SleepHandler.handleExpToggle} (SleepHandler.java:114-121): on a world without fatigue, a sleep toggles experience. */
    private void handleExpToggle(Player p) {
        boolean frozen = !p.cacheBool("freezexp", false);
        p.cache.put("freezexp", frozen);
        p.send(new Outbound.ExperienceToggle(frozen));
        String what = world.config.custom().wantOpenpkPoints() ? "points" : "experience";
        Items.message(p, frozen ? "You have @red@DISABLED@whi@ " + what + " gain!" : "You have @gre@ENABLED@whi@ " + what + " gain!");
    }

    private static void sendSleepFatigue(Player p, int fatigue) {
        p.send(new Outbound.SleepFatigue(fatigue, fatigueBytes(fatigue)));
    }

    /** {@code FatigueStruct} as the custom client reads it (PayloadCustomGenerator.java:365-370). */
    private static byte[] fatigueBytes(int fatigue) {
        int low = fatigue / (Player.MAX_FATIGUE / 100);
        int high = fatigue / (Player.MAX_FATIGUE / 750);
        return new byte[] {(byte) (low >> 8), (byte) low, (byte) (high >> 8), (byte) high};
    }
}
