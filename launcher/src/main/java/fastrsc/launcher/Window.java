package fastrsc.launcher;

import java.awt.BorderLayout;
import java.awt.CardLayout;
import java.awt.Desktop;
import java.awt.Font;
import java.awt.GridBagLayout;
import java.awt.Dimension;
import java.awt.FlowLayout;
import java.awt.GridLayout;
import java.io.IOException;
import java.io.Reader;
import java.io.Writer;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Locale;
import java.util.Properties;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.function.BooleanSupplier;
import javax.swing.BorderFactory;
import javax.swing.DefaultListModel;
import javax.swing.JButton;
import javax.swing.JComboBox;
import javax.swing.JFrame;
import javax.swing.JLabel;
import javax.swing.JList;
import javax.swing.JPanel;
import javax.swing.JProgressBar;
import javax.swing.JScrollPane;
import javax.swing.JTextField;
import javax.swing.ListSelectionModel;
import javax.swing.SwingUtilities;
import javax.swing.Timer;
import javax.swing.event.DocumentEvent;
import javax.swing.event.DocumentListener;

/**
 * The launcher's window (docs/launcher.md §8): signed in or not, the realms, the realm's worlds, the user's characters
 * in it, the clients the release offers for it, and Play. Every call to the website and every install runs on one worker
 * thread; the window is changed on Swing's.
 */
final class Window {

    private final SiteApi api;
    private final Places places;
    private final List<byte[]> trusted;
    /** The Java the clients run on in place of the release's runtime; null for none. */
    private final Path clientJava;
    private final String label;
    private final MachineStore store;
    private final ExecutorService work = Executors.newSingleThreadExecutor(r -> {
        Thread t = new Thread(r, "launcher-work");
        t.setDaemon(true);
        return t;
    });

    private final JFrame frame = new JFrame("FastRSC");
    private final JLabel who = new JLabel("Not signed in");
    private final JButton signButton = new JButton("Sign in");
    private final DefaultListModel<SiteApi.Realm> realmModel = new DefaultListModel<>();
    private final JList<SiteApi.Realm> realmList = new JList<>(realmModel);
    private final DefaultListModel<SiteApi.World> worldModel = new DefaultListModel<>();
    private final JList<SiteApi.World> worldList = new JList<>(worldModel);
    private final JTextField search = new JTextField();
    private final DefaultListModel<SiteApi.Character> characterModel = new DefaultListModel<>();
    private final JList<SiteApi.Character> characterList = new JList<>(characterModel);
    private final JComboBox<Release.Client> clientBox = new JComboBox<>();
    private final JButton play = new JButton("Play");
    /** For a client whose folder the user keeps scripts in and starts from the launcher: APOS, IdleRSC. */
    private final JButton scripts = new JButton("Script folder");
    private final JLabel status = new JLabel(" ");
    private final JProgressBar bar = new JProgressBar();
    /** The lists, or, while a sign-in waits, the code to type and where. */
    private final JPanel center = new JPanel(new CardLayout());
    private final JLabel codeWhere = new JLabel(" ", javax.swing.SwingConstants.CENTER);
    private final JLabel code = new JLabel(" ", javax.swing.SwingConstants.CENTER);

    /** The bar's value last handed to Swing, in thousandths; -1 hidden. */
    private volatile int shownPermille = -1;
    private volatile MachineStore.Machine machine;
    private volatile SiteApi.Me me;
    private List<SiteApi.World> worlds = List.of();
    private Release release;
    private final Properties settings = new Properties();
    private final BooleanSupplier restart;

    /**
     * {@code restart} starts the newer launcher just installed, true when it did, and this one then ends
     * ({@link Updater#restart}).
     */
    Window(SiteApi api, Places places, List<byte[]> trusted, Path clientJava, String label, BooleanSupplier restart) {
        this.api = api;
        this.restart = restart;
        this.places = places;
        this.trusted = trusted;
        this.clientJava = clientJava;
        this.label = label;
        this.store = new MachineStore(places.machineFile());
    }

    void show() {
        loadSettings();
        JPanel top = new JPanel(new BorderLayout(12, 0));
        top.setBackground(Theme.SURFACE);
        top.setBorder(BorderFactory.createCompoundBorder(BorderFactory.createMatteBorder(0, 0, 1, 0, Theme.LINE),
                BorderFactory.createEmptyBorder(8, 20, 8, 16)));
        JLabel brand = new JLabel("FastRSC");
        brand.setFont(brand.getFont().deriveFont(Font.BOLD, 18f));
        top.add(brand, BorderLayout.WEST);
        JPanel account = Theme.clear(new JPanel(new FlowLayout(FlowLayout.RIGHT, 10, 0)));
        // The website account's name, the server's text: never Swing's HTML.
        who.putClientProperty("html.disable", Boolean.TRUE);
        who.setForeground(Theme.TEXT_2);
        account.add(who);
        account.add(signButton);
        JPanel accountRow = Theme.clear(new JPanel(new GridBagLayout()));
        accountRow.add(account);
        top.add(accountRow, BorderLayout.EAST);

        realmList.setSelectionMode(ListSelectionModel.SINGLE_SELECTION);
        realmList.setCellRenderer(text(r -> r.key().substring(0, 1).toUpperCase(Locale.ROOT) + r.key().substring(1)
                + (r.label().isEmpty() ? "" : "  " + r.label())));
        worldList.setSelectionMode(ListSelectionModel.SINGLE_SELECTION);
        worldList.setCellRenderer(text(w -> w.world() + "    " + (!w.live() ? "offline" : w.full() ? "Full" : String.format(Locale.ROOT, "%,d", w.players()))));
        characterList.setSelectionMode(ListSelectionModel.SINGLE_SELECTION);
        characterList.setCellRenderer(text(c -> c.account() + "    combat " + c.combatLevel() + "    total " + c.totalLevel()
                + (c.online() == null ? "" : "    on " + c.online())));
        for (JList<?> l : List.of(realmList, worldList, characterList)) {
            l.setFixedCellHeight(32);
        }
        clientBox.setRenderer(text(c -> c == null ? "" : c.name()));
        Theme.primary(play);

        JPanel lists = Theme.clear(new JPanel(new GridLayout(1, 3, 16, 0)));
        lists.add(column("Realm", null, realmList));
        lists.add(column("World", null, worldList));
        lists.add(column("Character", search, characterList));

        code.setFont(Theme.mono(44f));
        code.setForeground(Theme.TEXT);
        codeWhere.setFont(codeWhere.getFont().deriveFont(15f));
        codeWhere.setForeground(Theme.TEXT_2);
        JPanel codeBox = Theme.clear(new JPanel(new GridLayout(2, 1, 0, 16)));
        codeBox.add(codeWhere);
        codeBox.add(code);
        JPanel codeCard = Theme.clear(new JPanel(new GridBagLayout()));
        codeCard.add(codeBox);
        center.setOpaque(false);
        center.add(lists, "lists");
        center.add(codeCard, "code");

        JPanel foot = Theme.clear(new JPanel(new BorderLayout(16, 0)));
        foot.setBorder(BorderFactory.createEmptyBorder(16, 0, 0, 0));
        status.setForeground(Theme.TEXT_2);
        bar.setMaximum(1000);
        bar.setVisible(false);
        bar.setPreferredSize(new Dimension(0, 4));
        JPanel state = Theme.clear(new JPanel(new GridLayout(2, 1, 0, 6)));
        state.add(status);
        state.add(Theme.clear(barHolder(bar)));
        JPanel actions = Theme.clear(new JPanel(new FlowLayout(FlowLayout.RIGHT, 8, 0)));
        clientBox.setPreferredSize(new Dimension(180, 32));
        play.setPreferredSize(new Dimension(96, 32));
        scripts.setPreferredSize(new Dimension(scripts.getPreferredSize().width, 32));
        scripts.setVisible(false);
        actions.add(scripts);
        actions.add(clientBox);
        actions.add(play);
        JPanel actionsRow = Theme.clear(new JPanel(new GridBagLayout()));
        actionsRow.add(actions);
        foot.add(state, BorderLayout.CENTER);
        foot.add(actionsRow, BorderLayout.EAST);

        JPanel card = Theme.card(new BorderLayout());
        card.setBorder(BorderFactory.createEmptyBorder(16, 16, 16, 16));
        card.add(center, BorderLayout.CENTER);
        card.add(foot, BorderLayout.SOUTH);
        JPanel page = new JPanel(new BorderLayout());
        page.setBackground(Theme.SURFACE);
        page.setBorder(BorderFactory.createEmptyBorder(16, 16, 16, 16));
        page.add(card, BorderLayout.CENTER);

        frame.setDefaultCloseOperation(JFrame.EXIT_ON_CLOSE);
        frame.getContentPane().setBackground(Theme.SURFACE);
        frame.getContentPane().add(top, BorderLayout.NORTH);
        frame.getContentPane().add(page, BorderLayout.CENTER);
        frame.setMinimumSize(new Dimension(760, 460));
        frame.setSize(920, 560);
        frame.setLocationRelativeTo(null);

        signButton.addActionListener(e -> {
            if (machine == null) {
                signIn();
            } else {
                signOut();
            }
        });
        realmList.addListSelectionListener(e -> {
            if (!e.getValueIsAdjusting()) {
                realmChosen();
            }
        });
        search.getDocument().addDocumentListener(new DocumentListener() {
            @Override
            public void insertUpdate(DocumentEvent e) {
                showCharacters();
            }

            @Override
            public void removeUpdate(DocumentEvent e) {
                showCharacters();
            }

            @Override
            public void changedUpdate(DocumentEvent e) {
                showCharacters();
            }
        });
        play.addActionListener(e -> play());
        scripts.addActionListener(e -> openScripts());
        clientBox.addActionListener(e -> {
            Release.Client c = (Release.Client) clientBox.getSelectedItem();
            scripts.setVisible(c != null && c.folder() != null && !c.byHand());
        });
        frame.setVisible(true);
        // Nothing focused until the keyboard is used, as on the site: no ring on the first control.
        frame.getRootPane().setFocusable(true);
        frame.getRootPane().requestFocusInWindow();
        showSignedIn();

        work.submit(this::start);
        new Timer(5000, e -> work.submit(this::refreshWorlds)).start();
    }

    // ---- on the worker ----

    private void start() {
        try {
            machine = store.load(api.site.toString());
            shareToken(machine);
        } catch (IOException e) {
            fail("Your sign-in could not be read: " + e.getMessage());
        }
        loadRelease();
        try {
            List<SiteApi.Realm> realms = api.realms();
            List<SiteApi.World> ws = api.worlds();
            SwingUtilities.invokeLater(() -> {
                worlds = ws;
                realmModel.clear();
                realms.forEach(realmModel::addElement);
                selectRealm(settings.getProperty("realm"));
            });
        } catch (IOException e) {
            fail("The website cannot be reached: " + e.getMessage());
        }
        loadMe();
    }

    private void loadMe() {
        if (machine == null) {
            SwingUtilities.invokeLater(this::showSignedIn);
            return;
        }
        try {
            SiteApi.Me m = api.me(machine.token());
            SwingUtilities.invokeLater(() -> {
                me = m;
                showSignedIn();
                realmChosen();
            });
        } catch (SiteApi.Failed e) {
            if (e.status == 401) {
                forget();
                say("Signed out: sign in again.");
            } else {
                fail(e.getMessage());
            }
        } catch (IOException e) {
            fail("The website cannot be reached: " + e.getMessage());
        }
    }

    /**
     * The latest release, taken when it is signed and not older than the newest taken before ({@link Release.Seen}),
     * which is recorded before it is used; else the one taken last. With that record unreadable, no release is taken
     * and the launcher does not update itself: the one taken last serves, and the status line says why.
     */
    private void loadRelease() {
        Release.Seen seen;
        try {
            seen = Release.Seen.read(places.seenFile());
        } catch (IOException e) {
            fail(e.getMessage());
            useRelease(cachedRelease(Release.Seen.NONE), false);
            return;
        }
        try {
            byte[] manifest = api.download(Release.FILE, Release.MAX_BYTES);
            String sig = new String(api.download(Release.SIGNATURE, 4096), StandardCharsets.US_ASCII);
            Release r = Release.verify(manifest, sig, trusted, seen);
            try {
                Release.Seen.of(r, manifest).write(places.seenFile());
            } catch (IOException e) {
                fail("The release " + r.serial() + " is not taken: its record could not be written (" + places.seenFile() + "): "
                        + e.getMessage());
                useRelease(cachedRelease(seen), false);
                return;
            }
            Files.createDirectories(places.data());
            Files.write(places.releaseFile(), manifest);
            Files.writeString(places.data().resolve(Release.SIGNATURE), sig, StandardCharsets.US_ASCII);
            useRelease(r, true);
        } catch (Release.Refused e) {
            fail(e.getMessage());
            useRelease(cachedRelease(seen), true);
        } catch (IOException e) {
            useRelease(cachedRelease(seen), true);
            if (release == null) {
                fail("No release of the clients could be read: " + e.getMessage());
            }
        }
    }

    /** The release taken last, verified again against {@code seen}; null for none. */
    private Release cachedRelease(Release.Seen seen) {
        try {
            byte[] manifest = Files.readAllBytes(places.releaseFile());
            String sig = Files.readString(places.data().resolve(Release.SIGNATURE), StandardCharsets.US_ASCII);
            return Release.verify(manifest, sig, trusted, seen);
        } catch (IOException | Release.Refused e) {
            return null;
        }
    }

    private void useRelease(Release r, boolean update) {
        SwingUtilities.invokeLater(() -> {
            release = r;
            showClients();
        });
        if (r != null && update) {
            work.submit(() -> {
                try {
                    if (Updater.install(r, Main.VERSION, places, new Installer(api, places.clients()))) {
                        if (restart.getAsBoolean()) {
                            System.exit(0);
                        }
                        say("Updated to " + r.launcher().version() + ": start the launcher again to use it.");
                    }
                } catch (IOException e) {
                    fail("The launcher's update could not be installed: " + e.getMessage());
                }
            });
        }
    }

    /**
     * The Java {@code client} runs on: the one given on the command line, else the release's runtime for this system
     * (installed first), else the launcher's own; null for a native client.
     */
    private Path runtimeFor(Release.Client client, Release r) throws IOException {
        if (client.runtime() == null) {
            return null;
        }
        if (clientJava != null) {
            return clientJava;
        }
        Release.Runtime rt = r.runtime(client.runtime(), places.os(), places.arch());
        if (rt == null) {
            return Launch.ownJava();
        }
        say("Installing the runtime…");
        try {
            return new Installer(api, places.clients(), this::progress).installRuntime(rt, places.data().resolve("runtimes"));
        } finally {
            progress(0, 0);
        }
    }

    private void refreshWorlds() {
        try {
            List<SiteApi.World> ws = api.worlds();
            SwingUtilities.invokeLater(() -> {
                worlds = ws;
                showWorlds();
            });
        } catch (IOException e) {
            // the next refresh tries again
        }
    }

    /**
     * A sign-in: the code the website gave shown large, with the one line that says where to type it, until it is
     * approved, lapses or fails; the browser opened at that page, which the code is never part of.
     */
    private void signIn() {
        if (signButton.hasFocus()) {
            frame.getRootPane().requestFocusInWindow();
        }
        signButton.setEnabled(false);
        say(" ");
        work.submit(() -> {
            try {
                MachineStore.Machine m = SignIn.run(api, label, this::showCode, this::browse, Duration.ofMinutes(10));
                store.save(m);
                machine = m;
                shareToken(m);
                say("Signed in.");
                loadMe();
            } catch (SignIn.Denied e) {
                say(" ");
            } catch (IOException e) {
                fail("Not signed in: " + e.getMessage());
            } finally {
                SwingUtilities.invokeLater(() -> {
                    ((CardLayout) center.getLayout()).show(center, "lists");
                    signButton.setEnabled(true);
                });
            }
        });
    }

    private void showCode(String userCode) {
        URI link = api.at("/link");
        String where = link.getHost() + (link.getPort() == -1 ? "" : ":" + link.getPort()) + link.getPath();
        SwingUtilities.invokeLater(() -> {
            codeWhere.setText("Enter this code at " + where);
            code.setText(userCode);
            ((CardLayout) center.getLayout()).show(center, "code");
        });
    }

    private void signOut() {
        MachineStore.Machine m = machine;
        work.submit(() -> {
            try {
                api.signOut(m.token());
            } catch (IOException e) {
                // signed out here all the same; the site's list still shows the machine to revoke
            }
            forget();
            say("Signed out.");
        });
    }

    /**
     * The session's token for the bots run from their folders ({@link Launch#TOKEN_FILE}), kept current at each start and
     * sign-in once {@link Places#folders} is there; Play and Script folder make it.
     */
    private void shareToken(MachineStore.Machine m) throws IOException {
        if (m != null && Files.isDirectory(places.folders())) {
            Launch.writeToken(places.folders(), m.token());
        }
    }

    private void forget() {
        try {
            store.clear();
            Files.deleteIfExists(places.folders().resolve(Launch.TOKEN_FILE));
        } catch (IOException e) {
            fail("Your sign-in could not be removed: " + e.getMessage());
        }
        machine = null;
        SwingUtilities.invokeLater(() -> {
            me = null;
            showSignedIn();
            showCharacters();
        });
    }

    private void browse(URI uri) {
        try {
            if (Desktop.isDesktopSupported() && Desktop.getDesktop().isSupported(Desktop.Action.BROWSE)) {
                Desktop.getDesktop().browse(uri);
                return;
            }
        } catch (IOException | UnsupportedOperationException e) {
            // the system's opener below
        }
        String os = places.os();
        List<String> cmd = os.equals("windows") ? List.of("rundll32", "url.dll,FileProtocolHandler", uri.toString())
                : os.equals("macos") ? List.of("open", uri.toString()) : List.of("xdg-open", uri.toString());
        try {
            new ProcessBuilder(cmd).start();
        } catch (IOException e) {
            say("Open " + uri + " in your browser.");
        }
    }

    private void play() {
        SiteApi.World w = worldList.getSelectedValue();
        SiteApi.Character c = characterList.getSelectedValue();
        Release.Client client = (Release.Client) clientBox.getSelectedItem();
        MachineStore.Machine m = machine;
        Release r = release;
        if (m == null || w == null || c == null || client == null || r == null) {
            say(m == null ? "Sign in first." : r == null ? "No release of the clients." : "Pick a world and a character.");
            return;
        }
        settings.setProperty("realm", c.realm());
        settings.setProperty("world", String.valueOf(w.world()));
        settings.setProperty("character", String.valueOf(c.id()));
        settings.setProperty("client", client.id());
        play.setEnabled(false);
        say("Starting " + client.name() + "…");
        work.submit(() -> {
            try {
                saveSettings();
                Release.Artifact a = client.artifact(places.os(), places.arch());
                if (a == null) {
                    fail(client.name() + " has no build for this system.");
                    return;
                }
                String address = me == null ? null : me.address(w.world());
                if (address == null) {
                    fail("World " + w.world() + " has no address for the launcher.");
                    return;
                }
                say("Installing " + client.name() + "…");
                Path dir;
                try {
                    dir = new Installer(api, places.clients(), this::progress).install(client, a);
                } finally {
                    progress(0, 0);
                }
                SiteApi.Login login = new SiteApi.Login(c.account(), m.token(), address);
                Path java = runtimeFor(client, r);
                boolean windows = places.os().equals("windows");
                Path folder = client.folder() == null ? null : Launch.folder(client, dir, java, places.folders(),
                        logins(client, m, me, w, c.account()), windows);
                if (client.byHand()) {
                    say(client.name() + " is ready in " + folder + ": run " + Launch.runScript(client, windows) + " there.");
                    browse(folder.toUri());
                    return;
                }
                Path log = places.logs().resolve(client.id() + "-" + login.account() + ".log");
                Launch.start(client, dir, Launch.workdir(client, dir, places.instances(), login.account()), java, folder, login, log);
                say(client.name() + ": " + login.account() + " on world " + w.world() + ".");
            } catch (SiteApi.Failed e) {
                if (e.status == 401) {
                    forget();
                    say("Signed out: sign in again.");
                } else {
                    fail(e.getMessage());
                }
            } catch (IOException | RuntimeException e) {
                fail(client.name() + " could not start: " + e.getMessage());
            } finally {
                SwingUtilities.invokeLater(() -> play.setEnabled(true));
            }
        });
    }

    /**
     * What the launcher writes in {@code client}'s folder: the session's token, the world played ({@code w}, null when
     * none was) and its character, and the user's characters of the realms {@code client} plays; none when signed out.
     */
    private Launch.Logins logins(Release.Client client, MachineStore.Machine m, SiteApi.Me who, SiteApi.World w,
            String account) {
        if (m == null || who == null) {
            return null;
        }
        java.util.Set<String> authentic = new java.util.HashSet<>();
        for (int i = 0; i < realmModel.size(); i++) {
            if (realmModel.get(i).authentic()) {
                authentic.add(realmModel.get(i).key());
            }
        }
        List<String> characters = new ArrayList<>();
        for (SiteApi.Character c : who.characters()) {
            if (client.realms().isEmpty() || client.realms().contains("authentic") && authentic.contains(c.realm())) {
                characters.add(c.account());
            }
        }
        return new Launch.Logins(m.token(), w == null ? null : who.address(w.world()), w == null ? null : account,
                characters);
    }

    /** The client's folder in {@code ~/FastRSC}, readied as Play readies it (its run script, {@code examples/}), opened. */
    private void openScripts() {
        Release.Client client = (Release.Client) clientBox.getSelectedItem();
        Release r = release;
        if (client == null || client.folder() == null || r == null) {
            return;
        }
        scripts.setEnabled(false);
        work.submit(() -> {
            try {
                Release.Artifact a = client.artifact(places.os(), places.arch());
                if (a == null) {
                    fail(client.name() + " has no build for this system.");
                    return;
                }
                say("Installing " + client.name() + "…");
                Path dir;
                try {
                    dir = new Installer(api, places.clients(), this::progress).install(client, a);
                } finally {
                    progress(0, 0);
                }
                Path folder = Launch.folder(client, dir, runtimeFor(client, r), places.folders(),
                        logins(client, machine, me, null, null), places.os().equals("windows"));
                say(client.name() + "'s folder: " + folder);
                browse(folder.toUri());
            } catch (IOException | RuntimeException e) {
                fail(client.name() + "'s folder could not be made: " + e.getMessage());
            } finally {
                SwingUtilities.invokeLater(() -> scripts.setEnabled(true));
            }
        });
    }

    // ---- on Swing's thread ----

    private void showSignedIn() {
        if (machine == null) {
            who.setText("Not signed in");
            signButton.setText("Sign in");
        } else {
            who.setText(me == null ? "Signed in" : me.user());
            signButton.setText("Sign out");
        }
    }

    private void selectRealm(String key) {
        int at = 0;
        for (int i = 0; i < realmModel.size(); i++) {
            if (realmModel.get(i).key().equals(key)) {
                at = i;
            }
        }
        if (!realmModel.isEmpty()) {
            realmList.setSelectedIndex(at);
        }
    }

    private String realm() {
        SiteApi.Realm r = realmList.getSelectedValue();
        return r == null ? null : r.key();
    }

    private void realmChosen() {
        showWorlds();
        showCharacters();
        showClients();
    }

    private void showWorlds() {
        String realm = realm();
        SiteApi.World was = worldList.getSelectedValue();
        int keep = was != null ? was.world() : Integer.parseInt(settings.getProperty("world", "0"));
        List<SiteApi.World> shown = new ArrayList<>();
        for (SiteApi.World w : worlds) {
            if (w.realm().equals(realm) && (me == null || me.worlds().stream().anyMatch(a -> a.world() == w.world()))) {
                shown.add(w);
            }
        }
        shown.sort(Comparator.comparing((SiteApi.World w) -> !w.live()).thenComparing(w -> -w.players()).thenComparing(SiteApi.World::world));
        worldModel.clear();
        shown.forEach(worldModel::addElement);
        for (int i = 0; i < shown.size(); i++) {
            if (shown.get(i).world() == keep) {
                worldList.setSelectedIndex(i);
                return;
            }
        }
        if (!shown.isEmpty()) {
            worldList.setSelectedIndex(0);
        }
    }

    private void showCharacters() {
        String realm = realm();
        String q = search.getText().strip().toLowerCase(Locale.ROOT);
        SiteApi.Character was = characterList.getSelectedValue();
        long keep = was != null ? was.id() : Long.parseLong(settings.getProperty("character", "0"));
        characterModel.clear();
        if (me == null) {
            return;
        }
        int at = -1;
        for (SiteApi.Character c : me.characters()) {
            if (c.realm().equals(realm) && (q.isEmpty() || c.account().toLowerCase(Locale.ROOT).contains(q))) {
                if (c.id() == keep) {
                    at = characterModel.size();
                }
                characterModel.addElement(c);
            }
        }
        if (at >= 0) {
            characterList.setSelectedIndex(at);
        } else if (characterModel.size() == 1) {
            characterList.setSelectedIndex(0);
        }
    }

    /**
     * The manifest's clients the chosen realm takes: one whose {@code realms} is empty, every realm; one that names
     * {@code authentic}, a realm whose worlds take the authentic clients.
     */
    private void showClients() {
        SiteApi.Realm realm = realmList.getSelectedValue();
        clientBox.removeAllItems();
        if (release == null) {
            return;
        }
        String keep = settings.getProperty("client");
        for (Release.Client c : release.clients()) {
            if (c.realms().isEmpty() || realm != null && realm.authentic() && c.realms().contains("authentic")) {
                clientBox.addItem(c);
                if (c.id().equals(keep)) {
                    clientBox.setSelectedItem(c);
                }
            }
        }
    }

    private void say(String text) {
        SwingUtilities.invokeLater(() -> {
            status.setForeground(Theme.TEXT_2);
            status.setText(text);
        });
    }

    /** {@link #say}, of something that went wrong: in the site's error colour. */
    private void fail(String text) {
        SwingUtilities.invokeLater(() -> {
            status.setForeground(Theme.DANGER);
            status.setText(text);
        });
    }

    /** The card's slim bar: {@code done} of {@code total} bytes; hidden for {@code total} 0. */
    private void progress(long done, long total) {
        int permille = total > 0 ? (int) Math.min(1000, done * 1000 / total) : -1;
        if (permille == shownPermille) {
            return;
        }
        shownPermille = permille;
        SwingUtilities.invokeLater(() -> {
            bar.setVisible(total > 0);
            if (total > 0) {
                bar.setValue(permille);
            }
        });
    }

    private void loadSettings() {
        Path f = places.settingsFile();
        if (Files.isRegularFile(f)) {
            try (Reader r = Files.newBufferedReader(f, StandardCharsets.UTF_8)) {
                settings.load(r);
            } catch (IOException e) {
                settings.clear();
            }
        }
    }

    private void saveSettings() {
        try {
            Files.createDirectories(places.config());
            try (Writer w = Files.newBufferedWriter(places.settingsFile(), StandardCharsets.UTF_8)) {
                settings.store(w, "fastrsc launcher: the last choices");
            }
        } catch (IOException e) {
            // the choices are a convenience
        }
    }

    private static JPanel column(String title, JTextField above, JList<?> list) {
        JPanel p = Theme.clear(new JPanel(new BorderLayout(0, 8)));
        JPanel head = Theme.clear(new JPanel(new BorderLayout(0, 8)));
        JLabel label = new JLabel(title);
        label.setFont(label.getFont().deriveFont(Font.BOLD));
        label.setForeground(Theme.TEXT_2);
        head.add(label, BorderLayout.NORTH);
        if (above != null) {
            above.setPreferredSize(new Dimension(0, 32));
            head.add(above, BorderLayout.SOUTH);
        }
        p.add(head, BorderLayout.NORTH);
        JScrollPane scroll = new JScrollPane(list);
        p.add(scroll, BorderLayout.CENTER);
        return p;
    }

    /** The slim bar, centred in its row of the status column. */
    private static JPanel barHolder(JProgressBar bar) {
        JPanel p = new JPanel(new BorderLayout());
        p.add(bar, BorderLayout.NORTH);
        return p;
    }

    private static <T> javax.swing.ListCellRenderer<? super T> text(java.util.function.Function<T, String> f) {
        javax.swing.DefaultListCellRenderer d = new javax.swing.DefaultListCellRenderer();
        return (list, value, index, selected, focus) -> {
            java.awt.Component c = d.getListCellRendererComponent(list, value == null ? "" : f.apply(value), index, selected, false);
            d.setBorder(BorderFactory.createEmptyBorder(0, 10, 0, 10));
            return c;
        };
    }
}
