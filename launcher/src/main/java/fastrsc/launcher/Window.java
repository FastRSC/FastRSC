package fastrsc.launcher;

import java.awt.BorderLayout;
import java.awt.CardLayout;
import java.awt.Component;
import java.awt.Desktop;
import java.awt.Dimension;
import java.awt.FlowLayout;
import java.awt.Font;
import java.awt.GridBagConstraints;
import java.awt.GridBagLayout;
import java.awt.GridLayout;
import java.awt.Insets;
import java.awt.Toolkit;
import java.awt.datatransfer.StringSelection;
import java.io.IOException;
import java.io.Reader;
import java.io.Writer;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Properties;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.function.BooleanSupplier;
import javax.swing.AbstractCellEditor;
import javax.swing.BorderFactory;
import javax.swing.ButtonGroup;
import javax.swing.DefaultComboBoxModel;
import javax.swing.JButton;
import javax.swing.JComboBox;
import javax.swing.JDialog;
import javax.swing.JFrame;
import javax.swing.JLabel;
import javax.swing.JMenuItem;
import javax.swing.JPanel;
import javax.swing.JPopupMenu;
import javax.swing.JProgressBar;
import javax.swing.JScrollPane;
import javax.swing.JTable;
import javax.swing.JTextField;
import javax.swing.JToggleButton;
import javax.swing.ListSelectionModel;
import javax.swing.SwingUtilities;
import javax.swing.Timer;
import javax.swing.table.AbstractTableModel;
import javax.swing.table.DefaultTableCellRenderer;
import javax.swing.table.TableCellEditor;
import javax.swing.table.TableCellRenderer;

/**
 * The launcher's window (docs/launcher-tunnel.md §3.1, its layout the user's): a tab a realm, the characters under it,
 * each with its world for that realm (its file's line, written at once when chosen) and where it is online, the client,
 * its Folder and Play; the account menu with the settings (the machine token, each realm's port). Every call to the
 * website and every install runs on one worker thread; the window is changed on Swing's.
 */
final class Window {

    private final SiteApi api;
    private final Places places;
    private final List<byte[]> trusted;
    /** The Java the clients run on in place of the release's runtime; null for none. */
    private final Path clientJava;
    private final String label;
    private final MachineStore store;
    private final MachineToken token;
    private final Characters characters;
    private final Tunnel tunnel;
    private final ExecutorService work = Executors.newSingleThreadExecutor(r -> {
        Thread t = new Thread(r, "launcher-work");
        t.setDaemon(true);
        return t;
    });

    private final JFrame frame = new JFrame("FastRSC");
    private final JButton account = new JButton("Sign in");
    private final JPanel tabs = Theme.segments(new GridLayout(1, 0, 2, 0));
    private final ButtonGroup tabGroup = new ButtonGroup();
    private final Rows rows = new Rows();
    private final JTable table = new JTable(rows);
    private final JComboBox<Release.Client> clientBox = new JComboBox<>();
    private final JButton play = new JButton("Play");
    private final JButton folderButton = new JButton("Folder");
    private final JLabel status = new JLabel(" ");
    /** What a client of the user's own connects with, shown while Custom is the client. */
    private final JPanel custom = Theme.clear(new JPanel(new GridBagLayout()));
    private final Map<String, JLabel> customValues = new LinkedHashMap<>();
    private final Map<String, String> customFull = new java.util.concurrent.ConcurrentHashMap<>();
    private final JProgressBar bar = new JProgressBar();
    /** The characters, or, while a sign-in waits, the code to type and where. */
    private final JPanel center = new JPanel(new CardLayout());
    private final JLabel codeWhere = new JLabel(" ", javax.swing.SwingConstants.CENTER);
    private final JLabel code = new JLabel(" ", javax.swing.SwingConstants.CENTER);

    /** The bar's value last handed to Swing, in thousandths; -1 hidden. */
    private volatile int shownPermille = -1;
    private volatile MachineStore.Machine machine;
    private String realm;
    private Release release;
    private final Properties settings = new Properties();
    private final BooleanSupplier restart;

    /**
     * {@code restart} starts the newer launcher just installed, true when it did, and this one then ends
     * ({@link Updater#restart}).
     */
    Window(SiteApi api, Places places, List<byte[]> trusted, Path clientJava, String label, MachineToken token,
            BooleanSupplier restart) {
        this.api = api;
        this.restart = restart;
        this.places = places;
        this.trusted = trusted;
        this.clientJava = clientJava;
        this.label = label;
        this.token = token;
        this.store = new MachineStore(places.machineFile());
        this.characters = new Characters(places.characters());
        this.tunnel = new Tunnel(api, () -> machine == null ? null : machine.token(), token, characters, line -> {});
    }

    /** The look installed and the window shown, on Swing's thread. */
    static void open(SiteApi api, Places places, List<byte[]> trusted, Path clientJava, String label, MachineToken token,
            BooleanSupplier restart) {
        SwingUtilities.invokeLater(() -> {
            if (!Theme.install()) {
                try {
                    javax.swing.UIManager.setLookAndFeel(javax.swing.UIManager.getSystemLookAndFeelClassName());
                } catch (ReflectiveOperationException | javax.swing.UnsupportedLookAndFeelException e) {
                    // the default look stays
                }
            }
            new Window(api, places, trusted, clientJava, label, token, restart).show();
        });
    }

    void show() {
        loadSettings();
        realm = settings.getProperty("realm");
        JPanel top = new JPanel(new BorderLayout(12, 0));
        top.setBackground(Theme.SURFACE);
        top.setBorder(BorderFactory.createCompoundBorder(BorderFactory.createMatteBorder(0, 0, 1, 0, Theme.LINE),
                BorderFactory.createEmptyBorder(8, 20, 8, 16)));
        JLabel brand = new JLabel("FastRSC");
        brand.setFont(Theme.font(Theme.FONT, Font.BOLD, 18f));
        top.add(brand, BorderLayout.WEST);
        // The website account's name, the server's text: never Swing's HTML.
        account.putClientProperty("html.disable", Boolean.TRUE);
        JPanel accountRow = Theme.clear(new JPanel(new GridBagLayout()));
        accountRow.add(account);
        top.add(accountRow, BorderLayout.EAST);

        table.setRowHeight(36);
        table.setShowGrid(false);
        table.setShowHorizontalLines(true);
        table.setIntercellSpacing(new Dimension(0, 1));
        table.setSelectionMode(ListSelectionModel.SINGLE_SELECTION);
        table.setFillsViewportHeight(true);
        table.getTableHeader().setReorderingAllowed(false);
        table.getTableHeader().setResizingAllowed(false);
        table.putClientProperty("terminateEditOnFocusLost", Boolean.TRUE);
        table.getColumnModel().getColumn(1).setCellEditor(new WorldEditor());
        table.getColumnModel().getColumn(1).setCellRenderer(new WorldRenderer());
        table.getColumnModel().getColumn(1).setPreferredWidth(200);
        DefaultTableCellRenderer plain = new DefaultTableCellRenderer();
        plain.putClientProperty("html.disable", Boolean.TRUE);
        table.setDefaultRenderer(String.class, plain);
        table.getColumnModel().getColumn(0).setCellRenderer(new NameRenderer());
        table.getColumnModel().getColumn(2).setCellRenderer(new OnlineRenderer());
        TableCellRenderer head = table.getTableHeader().getDefaultRenderer();
        table.getTableHeader().setDefaultRenderer((t, value, selected, focus, row, column) -> {
            Component c = head.getTableCellRendererComponent(t, value == null ? "" : value.toString().toUpperCase(Locale.ROOT),
                    selected, focus, row, column);
            if (c instanceof JLabel l) {
                l.setHorizontalAlignment(javax.swing.SwingConstants.LEADING);
            }
            return c;
        });
        clientBox.setRenderer(text(c -> c == null ? "" : c.name()));
        Theme.primary(play);

        code.setFont(Theme.mono(44f));
        code.setForeground(Theme.TEXT);
        codeWhere.setFont(codeWhere.getFont().deriveFont(15f));
        codeWhere.setForeground(Theme.TEXT_2);
        JPanel codeBox = Theme.clear(new JPanel(new GridLayout(2, 1, 0, 16)));
        codeBox.add(codeWhere);
        codeBox.add(code);
        JPanel codeCard = Theme.clear(new JPanel(new GridBagLayout()));
        codeCard.add(codeBox);
        JPanel list = Theme.clear(new JPanel(new BorderLayout(0, 12)));
        JPanel tabRow = Theme.clear(new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0)));
        tabRow.add(tabs);
        list.add(tabRow, BorderLayout.NORTH);
        list.add(new JScrollPane(table), BorderLayout.CENTER);
        buildCustom();
        list.add(custom, BorderLayout.SOUTH);
        center.setOpaque(false);
        center.add(list, "list");
        center.add(codeCard, "code");

        JPanel actions = Theme.clear(new JPanel(new BorderLayout()));
        JPanel left = Theme.clear(new JPanel(new FlowLayout(FlowLayout.LEFT, 8, 0)));
        JLabel clientLabel = new JLabel("Client");
        clientLabel.setForeground(Theme.TEXT_2);
        clientBox.setPreferredSize(new Dimension(180, 32));
        folderButton.setPreferredSize(new Dimension(folderButton.getPreferredSize().width, 32));
        play.setPreferredSize(new Dimension(96, 32));
        left.add(clientLabel);
        left.add(clientBox);
        left.add(folderButton);
        actions.add(left, BorderLayout.WEST);
        actions.add(play, BorderLayout.EAST);
        status.setForeground(Theme.TEXT_2);
        bar.setMaximum(1000);
        bar.setVisible(false);
        bar.setPreferredSize(new Dimension(0, 4));
        JPanel state = Theme.clear(new JPanel(new GridLayout(2, 1, 0, 6)));
        state.add(status);
        JPanel barHolder = Theme.clear(new JPanel(new BorderLayout()));
        barHolder.add(bar, BorderLayout.NORTH);
        state.add(barHolder);
        JPanel foot = Theme.clear(new JPanel(new BorderLayout(0, 10)));
        foot.setBorder(BorderFactory.createEmptyBorder(16, 0, 0, 0));
        foot.add(actions, BorderLayout.NORTH);
        foot.add(state, BorderLayout.CENTER);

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
        frame.setMinimumSize(new Dimension(620, 420));
        frame.setSize(760, 520);
        frame.setLocationRelativeTo(null);

        account.addActionListener(e -> {
            if (machine == null) {
                signIn();
            } else {
                accountMenu();
            }
        });
        play.addActionListener(e -> play());
        clientBox.addActionListener(e -> showCustom());
        table.getSelectionModel().addListSelectionListener(e -> showCustom());
        folderButton.addActionListener(e -> openFolder());
        frame.setVisible(true);
        // Nothing focused until the keyboard is used, as on the site: no ring on the first control.
        frame.getRootPane().setFocusable(true);
        frame.getRootPane().requestFocusInWindow();
        showSignedIn();

        tunnel.onChange(() -> SwingUtilities.invokeLater(this::showDirectory));
        work.submit(this::start);
        new Timer(5000, e -> work.submit(this::refresh)).start();
        watchFiles();
    }

    // ---- on the worker ----

    private void start() {
        try {
            machine = store.load(api.site.toString());
        } catch (IOException e) {
            fail("Your sign-in could not be read: " + e.getMessage());
        }
        loadRelease();
        refresh();
        listen();
    }

    /** The website read again; signed out at its word that the session is gone. */
    private void refresh() {
        try {
            tunnel.refresh();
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

    /** Each realm's port bound: its setting, else its default. */
    private void listen() {
        Map<String, Integer> wanted = ports();
        Map<String, String> failed = tunnel.listen(wanted);
        if (!failed.isEmpty()) {
            fail(String.join("; ", failed.values()));
        }
    }

    /** Each realm's port as set, by realm. */
    private Map<String, Integer> ports() {
        return Headless.ports(settings, tunnel.directory().realms());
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

    /**
     * A sign-in: the code the website gave shown large, with the one line that says where to type it, until it is
     * approved, lapses or fails; the browser opened at that page, which the code is never part of.
     */
    private void signIn() {
        frame.getRootPane().requestFocusInWindow();
        account.setEnabled(false);
        say(" ");
        work.submit(() -> {
            try {
                MachineStore.Machine m = SignIn.run(api, label, this::showCode, this::browse, Duration.ofMinutes(10));
                store.save(m);
                machine = m;
                say("Signed in.");
                refresh();
            } catch (SignIn.Denied e) {
                say(" ");
            } catch (IOException e) {
                fail("Not signed in: " + e.getMessage());
            } finally {
                SwingUtilities.invokeLater(() -> {
                    ((CardLayout) center.getLayout()).show(center, "list");
                    account.setEnabled(true);
                    showSignedIn();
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

    private void forget() {
        try {
            store.clear();
        } catch (IOException e) {
            fail("Your sign-in could not be removed: " + e.getMessage());
        }
        machine = null;
        tunnel.signedOut();
        SwingUtilities.invokeLater(this::showSignedIn);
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
        int row = table.getSelectedRow();
        String name = row < 0 ? null : rows.name(row);
        Release.Client client = (Release.Client) clientBox.getSelectedItem();
        Release r = release;
        String at = realm;
        if (client == CUSTOM) {
            return;
        }
        if (machine == null || name == null || client == null || r == null || at == null) {
            say(machine == null ? "Sign in first." : r == null ? "No release of the clients." : "Pick a character.");
            return;
        }
        int port = tunnel.port(at);
        if (port == 0) {
            fail(cap(at) + " has no port: see Settings.");
            return;
        }
        settings.setProperty("realm", at);
        settings.setProperty("character", name);
        settings.setProperty("client", client.id());
        play.setEnabled(false);
        say("Starting " + client.name() + "…");
        work.submit(() -> {
            try {
                saveSettings();
                Path dir = install(client);
                if (dir == null) {
                    return;
                }
                Path java = runtimeFor(client, r);
                boolean windows = places.os().equals("windows");
                Path folder = Launch.folder(client, dir, java, places.folders(), setup(client, port, name), windows);
                if (client.byHand()) {
                    say(client.name() + " is ready in " + folder + ": run " + Launch.runScript(client, windows) + " there.");
                    browse(folder.toUri());
                    return;
                }
                Path log = places.logs().resolve(client.id() + "-" + name + ".log");
                Launch.start(client, dir, folder, java, folder, token.file(), name, log);
                say(client.name() + ": " + name + ".");
            } catch (IOException | RuntimeException e) {
                fail(client.name() + " could not start: " + e.getMessage());
            } finally {
                SwingUtilities.invokeLater(() -> play.setEnabled(true));
            }
        });
    }

    /** {@code client} installed for this system: its folder; null, said why, for none. */
    private Path install(Release.Client client) throws IOException {
        Release.Artifact a = client.artifact(places.os(), places.arch());
        if (a == null) {
            fail(client.name() + " has no build for this system.");
            return null;
        }
        say("Installing " + client.name() + "…");
        try {
            return new Installer(api, places.clients(), this::progress).install(client, a);
        } finally {
            progress(0, 0);
        }
    }

    /** What {@code client}'s folder is made for: the token, the realm's port, the user's characters, the one played. */
    private ClientConfigs.Setup setup(Release.Client client, int port, String played) {
        List<String> names = new ArrayList<>(tunnel.directory().characterNames());
        var rsa = tunnel.rsa();
        return new ClientConfigs.Setup(token.token(), port, names, played, rsa.exponent(), rsa.modulus());
    }

    /** The client's folder in {@code ~/FastRSC}, readied as Play readies it, opened. */
    private void openFolder() {
        Release.Client client = (Release.Client) clientBox.getSelectedItem();
        if (client == CUSTOM) {
            work.submit(() -> {
                try {
                    browse(Files.createDirectories(places.folders()).toUri());
                } catch (IOException e) {
                    fail(places.folders() + " could not be made: " + e.getMessage());
                }
            });
            return;
        }
        Release r = release;
        String at = realm;
        if (client == null || client.folder() == null || r == null) {
            return;
        }
        folderButton.setEnabled(false);
        work.submit(() -> {
            try {
                Path dir = install(client);
                if (dir == null) {
                    return;
                }
                Path folder = Launch.folder(client, dir, runtimeFor(client, r), places.folders(),
                        setup(client, at == null ? 0 : tunnel.port(at), null), places.os().equals("windows"));
                say(client.name() + "'s folder: " + folder);
                browse(folder.toUri());
            } catch (IOException | RuntimeException e) {
                fail(client.name() + "'s folder could not be made: " + e.getMessage());
            } finally {
                SwingUtilities.invokeLater(() -> folderButton.setEnabled(true));
            }
        });
    }

    /** The machine token new, written to its file and to every client's account files. */
    private void regenerate(JTextField shown) {
        work.submit(() -> {
            try {
                String t = token.regenerate();
                ClientConfigs.tokenEverywhere(release, places.folders(), t);
                SwingUtilities.invokeLater(() -> shown.setText(t));
                say("A new machine token.");
            } catch (IOException e) {
                fail("The machine token could not be written: " + e.getMessage());
            }
        });
    }

    /** The characters' folder watched: a file changed by anything shows at once. */
    private void watchFiles() {
        Thread t = new Thread(() -> {
            try {
                Files.createDirectories(characters.folder());
                try (var w = characters.folder().getFileSystem().newWatchService()) {
                    characters.folder().register(w, java.nio.file.StandardWatchEventKinds.ENTRY_CREATE,
                            java.nio.file.StandardWatchEventKinds.ENTRY_MODIFY, java.nio.file.StandardWatchEventKinds.ENTRY_DELETE);
                    while (true) {
                        var key = w.take();
                        key.pollEvents();
                        key.reset();
                        SwingUtilities.invokeLater(this::showDirectory);
                    }
                }
            } catch (IOException | InterruptedException | RuntimeException e) {
                // the poll shows the files every 5 s still
            }
        }, "watch characters");
        t.setDaemon(true);
        t.start();
    }

    // ---- on Swing's thread ----

    private void showSignedIn() {
        if (machine == null) {
            account.setText("Sign in");
        } else {
            SiteApi.Me me = tunnel.directory().me();
            account.setText((me == null ? "Signed in" : me.user()) + " ▾");
        }
    }

    private void accountMenu() {
        JPopupMenu menu = new JPopupMenu();
        JMenuItem s = new JMenuItem("Settings");
        s.addActionListener(e -> settingsDialog());
        JMenuItem out = new JMenuItem("Sign out");
        out.addActionListener(e -> signOut());
        menu.add(s);
        menu.add(out);
        menu.show(account, 0, account.getHeight());
    }

    private void settingsDialog() {
        JDialog d = new JDialog(frame, "Settings", true);
        JPanel p = Theme.card(new GridBagLayout());
        p.setBorder(BorderFactory.createEmptyBorder(16, 16, 16, 16));
        GridBagConstraints c = new GridBagConstraints();
        c.insets = new Insets(6, 6, 6, 6);
        c.anchor = GridBagConstraints.WEST;
        JTextField shown = new JTextField(token.token(), 22);
        shown.setEditable(false);
        shown.setFont(Theme.mono(14f));
        JButton copy = new JButton("Copy");
        copy.addActionListener(e -> Toolkit.getDefaultToolkit().getSystemClipboard().setContents(new StringSelection(shown.getText()),
                null));
        JButton regenerate = new JButton("Regenerate");
        regenerate.addActionListener(e -> regenerate(shown));
        c.gridy = 0;
        p.add(new JLabel("Machine token"), c);
        p.add(shown, c);
        p.add(copy, c);
        p.add(regenerate, c);
        Map<String, JTextField> fields = new LinkedHashMap<>();
        for (Map.Entry<String, Integer> e : ports().entrySet()) {
            c.gridy++;
            JTextField f = new JTextField(String.valueOf(e.getValue()), 6);
            fields.put(e.getKey(), f);
            c.gridx = 0;
            p.add(new JLabel(cap(e.getKey()) + " port"), c);
            c.gridx = 1;
            p.add(f, c);
            c.gridx = GridBagConstraints.RELATIVE;
        }
        JButton save = new JButton("Save");
        Theme.primary(save);
        save.addActionListener(e -> {
            for (Map.Entry<String, JTextField> f : fields.entrySet()) {
                String v = f.getValue().getText().strip();
                if (!v.matches("[0-9]{1,5}") || Integer.parseInt(v) < 1 || Integer.parseInt(v) > 65535) {
                    fail(cap(f.getKey()) + "'s port is a number from 1 to 65535.");
                    return;
                }
                settings.setProperty("port." + f.getKey(), v);
            }
            d.dispose();
            work.submit(() -> {
                saveSettings();
                listen();
            });
        });
        c.gridy++;
        c.gridx = 3;
        c.anchor = GridBagConstraints.EAST;
        p.add(save, c);
        d.getContentPane().add(p);
        d.pack();
        d.setLocationRelativeTo(frame);
        d.setVisible(true);
    }

    /** The realms' tabs, the realm's characters and the clients, from the website's last word and the files. */
    private void showDirectory() {
        showSignedIn();
        Directory d = tunnel.directory();
        List<String> keys = new ArrayList<>();
        for (SiteApi.Realm r : d.realms()) {
            keys.add(r.key().toLowerCase(Locale.ROOT));
        }
        if (realm == null || !keys.contains(realm)) {
            realm = keys.isEmpty() ? null : keys.get(0);
        }
        if (tabs.getComponentCount() != keys.size()) {
            tabs.removeAll();
            for (String k : keys) {
                JToggleButton b = Theme.segment(new JToggleButton(cap(k)));
                b.setPreferredSize(new Dimension(Math.max(96, b.getPreferredSize().width), 26));
                b.setSelected(k.equals(realm));
                b.addActionListener(e -> {
                    realm = k;
                    showDirectory();
                    showClients();
                });
                tabGroup.add(b);
                tabs.add(b);
            }
            tabs.revalidate();
            showClients();
        }
        if (table.isEditing()) {
            return;
        }
        String selected = table.getSelectedRow() < 0 ? settings.getProperty("character") : rows.name(table.getSelectedRow());
        rows.show(d, realm);
        for (int i = 0; i < rows.getRowCount(); i++) {
            if (rows.name(i).equalsIgnoreCase(String.valueOf(selected))) {
                table.setRowSelectionInterval(i, i);
            }
        }
        if (table.getSelectedRow() < 0 && rows.getRowCount() > 0) {
            table.setRowSelectionInterval(0, 0);
        }
    }

    /**
     * The manifest's clients the realm takes: one whose {@code realms} is empty, every realm; one that names
     * {@code authentic}, a realm whose worlds take the authentic clients.
     */
    private void showClients() {
        boolean authentic = false;
        for (SiteApi.Realm r : tunnel.directory().realms()) {
            if (r.key().equalsIgnoreCase(String.valueOf(realm))) {
                authentic = r.authentic();
            }
        }
        Release.Client was = (Release.Client) clientBox.getSelectedItem();
        String keep = was != null ? was.id() : settings.getProperty("client");
        clientBox.removeAllItems();
        for (Release.Client c : release == null ? List.<Release.Client>of() : release.clients()) {
            if (c.realms().isEmpty() || authentic && c.realms().contains("authentic")) {
                clientBox.addItem(c);
                if (c.id().equals(keep)) {
                    clientBox.setSelectedItem(c);
                }
            }
        }
        clientBox.addItem(CUSTOM);
        if (CUSTOM.id().equals(keep)) {
            clientBox.setSelectedItem(CUSTOM);
        }
        showCustom();
    }

    /** The Client list's last entry: a client of the user's own, which the launcher does not start. */
    static final Release.Client CUSTOM = new Release.Client("custom", "Custom", "", null, "", List.of(), List.of(),
            Release.Client.INSTALL, null, false, null, null, null);

    /** Custom's details, two to a row, each a label, its value and, for what is copied, Copy; text on one baseline. */
    private void buildCustom() {
        custom.setBorder(BorderFactory.createEmptyBorder(10, 4, 0, 0));
        String[][] layout = {{"Host", "Port"}, {"Username", "Password"}, {"RSA exponent", "RSA modulus"}};
        JButton measure = new JButton("Copy");
        measure.putClientProperty("JButton.buttonType", "borderless");
        int rowHeight = measure.getPreferredSize().height;
        GridBagConstraints c = new GridBagConstraints();
        c.insets = new Insets(0, 0, 0, 10);
        c.anchor = GridBagConstraints.BASELINE_LEADING;
        c.gridy = -1;
        for (String[] row : layout) {
            c.gridy++;
            c.gridx = 0;
            for (String name : row) {
                JLabel l = new JLabel(name);
                l.setForeground(Theme.TEXT_2);
                l.setPreferredSize(new Dimension(l.getPreferredSize().width, rowHeight));
                c.weightx = 0;
                custom.add(l, c);
                c.gridx++;
                JLabel v = new JLabel();
                v.setFont(Theme.mono(12f));
                v.putClientProperty("html.disable", Boolean.TRUE);
                customValues.put(name, v);
                custom.add(v, c);
                c.gridx++;
                if (name.equals("Password") || name.startsWith("RSA")) {
                    JButton b = new JButton("Copy");
                    b.putClientProperty("JButton.buttonType", "borderless");
                    b.addActionListener(e -> Toolkit.getDefaultToolkit().getSystemClipboard()
                            .setContents(new StringSelection(customFull.getOrDefault(name, v.getText())), null));
                    c.weightx = row[row.length - 1].equals(name) ? 1 : 0;
                    custom.add(b, c);
                } else if (row[row.length - 1].equals(name)) {
                    c.weightx = 1;
                    custom.add(javax.swing.Box.createHorizontalGlue(), c);
                }
                c.gridx++;
            }
        }
        custom.setVisible(false);
    }

    /** A value shown in full, or, past {@code max} characters, its ends; Copy copies it whole. */
    private void showValue(String name, String value, int max) {
        customFull.put(name, value);
        customValues.get(name).setText(value.length() <= max ? value
                : value.substring(0, max / 2 - 1) + "…" + value.substring(value.length() - (max / 2 - 1)));
    }

    /**
     * Custom's details, with Custom the client: the realm's port, the selected character, the token, the launcher's key.
     * Play starts nothing then, and Folder opens {@code ~/FastRSC}.
     */
    private void showCustom() {
        boolean on = clientBox.getSelectedItem() == CUSTOM;
        play.setEnabled(!on);
        if (on) {
            int row = table.getSelectedRow();
            int port = realm == null ? 0 : tunnel.port(realm);
            showValue("Host", ClientConfigs.HOST, 40);
            showValue("Port", port == 0 ? "—" : String.valueOf(port), 40);
            showValue("Username", row < 0 ? "" : rows.name(row), 40);
            showValue("Password", token.token(), 40);
            showValue("RSA exponent", tunnel.rsa().exponent().toString(), 40);
            showValue("RSA modulus", tunnel.rsa().modulus().toString(), 22);
        }
        if (custom.isVisible() != on) {
            custom.setVisible(on);
            custom.revalidate();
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
                settings.store(w, "fastrsc launcher: the last choices and the realms' ports");
            }
        } catch (IOException e) {
            // the choices are a convenience
        }
    }

    static String cap(String key) {
        return key.isEmpty() ? key : key.substring(0, 1).toUpperCase(Locale.ROOT) + key.substring(1);
    }

    private static <T> javax.swing.ListCellRenderer<? super T> text(java.util.function.Function<T, String> f) {
        javax.swing.DefaultListCellRenderer d = new javax.swing.DefaultListCellRenderer();
        return (list, value, index, selected, focus) -> {
            Component c = d.getListCellRendererComponent(list, value == null ? "" : f.apply(value), index, selected, false);
            d.setBorder(BorderFactory.createEmptyBorder(0, 10, 0, 10));
            return c;
        };
    }

    /** One choice of a character's world: {@code default} or a world's number, as the window shows it. */
    record Choice(String value, String shown) {
        @Override
        public String toString() {
            return shown;
        }
    }

    /** The choices of {@code realm}: {@code Default (n)}, n the world it picks now, then each world, its population. */
    static List<Choice> choices(Directory d, String realm) {
        List<Choice> out = new ArrayList<>();
        Directory.World def = d.defaultWorld(realm);
        out.add(new Choice(Characters.DEFAULT, "Default (" + (def == null ? "—" : String.valueOf(def.world())) + ")"));
        for (Directory.World w : d.worlds(realm)) {
            out.add(new Choice(String.valueOf(w.world()), w.world() + "    " + (!w.live() ? "offline" : w.full() ? "Full"
                    : String.format(Locale.ROOT, "%,d", w.players()))));
        }
        return out;
    }

    /** The table's rows: a character a row, its world in the realm by its file, where it is online. */
    private final class Rows extends AbstractTableModel {
        private final List<String> names = new ArrayList<>();
        private final List<String> worlds = new ArrayList<>();
        private final List<String> online = new ArrayList<>();
        private List<Choice> choices = List.of();

        void show(Directory d, String at) {
            names.clear();
            worlds.clear();
            online.clear();
            choices = at == null ? List.of() : Window.choices(d, at);
            if (at != null) {
                for (String n : d.characterNames()) {
                    names.add(n);
                    String w;
                    try {
                        w = characters.world(n, at);
                    } catch (IOException e) {
                        w = Characters.DEFAULT;
                    }
                    worlds.add(w);
                    Integer on = d.online(n);
                    online.add(on == null ? "—" : "world " + on);
                }
            }
            fireTableDataChanged();
        }

        String name(int row) {
            return names.get(row);
        }

        Choice choice(int row) {
            String w = worlds.get(row);
            for (Choice c : choices) {
                if (c.value().equals(w)) {
                    return c;
                }
            }
            return new Choice(w, w);
        }

        @Override
        public int getRowCount() {
            return names.size();
        }

        @Override
        public int getColumnCount() {
            return 3;
        }

        @Override
        public String getColumnName(int column) {
            return switch (column) {
                case 0 -> "Character";
                case 1 -> "World";
                default -> "Online";
            };
        }

        @Override
        public Class<?> getColumnClass(int column) {
            return column == 1 ? Choice.class : String.class;
        }

        @Override
        public Object getValueAt(int row, int column) {
            return switch (column) {
                case 0 -> names.get(row);
                case 1 -> choice(row);
                default -> online.get(row);
            };
        }

        @Override
        public boolean isCellEditable(int row, int column) {
            return column == 1;
        }

        @Override
        public void setValueAt(Object value, int row, int column) {
            if (!(value instanceof Choice c) || realm == null) {
                return;
            }
            worlds.set(row, c.value());
            String name = names.get(row);
            String at = realm;
            try {
                characters.write(name, at, c.value());
            } catch (IOException | IllegalArgumentException e) {
                fail(name + "'s world could not be written: " + e.getMessage());
            }
            fireTableRowsUpdated(row, row);
        }

        List<Choice> choices() {
            return choices;
        }
    }

    /** A character's name, in the weight the site sets names in its tables. */
    private static final class NameRenderer extends DefaultTableCellRenderer {
        NameRenderer() {
            putClientProperty("html.disable", Boolean.TRUE);
        }

        @Override
        public Component getTableCellRendererComponent(JTable t, Object value, boolean selected, boolean focus, int row,
                int column) {
            Component c = super.getTableCellRendererComponent(t, value, selected, focus, row, column);
            c.setFont(Theme.font(Theme.FONT_SEMIBOLD, Font.PLAIN, Theme.FS_BODY));
            return c;
        }
    }

    /** Where a character is online; its dash, offline, in the site's third ink. */
    private static final class OnlineRenderer extends DefaultTableCellRenderer {
        @Override
        public Component getTableCellRendererComponent(JTable t, Object value, boolean selected, boolean focus, int row,
                int column) {
            Component c = super.getTableCellRendererComponent(t, value, selected, focus, row, column);
            c.setForeground("—".equals(value) ? Theme.TEXT_3 : Theme.TEXT);
            return c;
        }
    }

    private final class WorldRenderer extends DefaultTableCellRenderer {
        @Override
        public Component getTableCellRendererComponent(JTable t, Object value, boolean selected, boolean focus, int row,
                int column) {
            Component c = super.getTableCellRendererComponent(t, value == null ? "" : value.toString() + "  ▾", selected, false,
                    row, column);
            putClientProperty("html.disable", Boolean.TRUE);
            return c;
        }
    }

    /** A character's world chosen from its list, written to its file at once. */
    private final class WorldEditor extends AbstractCellEditor implements TableCellEditor {
        private final JComboBox<Choice> box = new JComboBox<>();

        WorldEditor() {
            box.addActionListener(e -> {
                if (box.isPopupVisible() || box.hasFocus()) {
                    stopCellEditing();
                }
            });
        }

        @Override
        public Object getCellEditorValue() {
            return box.getSelectedItem();
        }

        @Override
        public Component getTableCellEditorComponent(JTable t, Object value, boolean selected, int row, int column) {
            box.setModel(new DefaultComboBoxModel<>(rows.choices().toArray(new Choice[0])));
            Choice now = (Choice) value;
            for (int i = 0; i < box.getItemCount(); i++) {
                if (box.getItemAt(i).value().equals(now.value())) {
                    box.setSelectedIndex(i);
                }
            }
            SwingUtilities.invokeLater(box::showPopup);
            return box;
        }
    }
}
