package fastrsc.launcher;

import com.formdev.flatlaf.FlatClientProperties;
import java.awt.BorderLayout;
import java.awt.CardLayout;
import java.awt.Component;
import java.awt.Dimension;
import java.awt.FlowLayout;
import java.awt.Font;
import java.awt.GridBagConstraints;
import java.awt.GridBagLayout;
import java.awt.GridLayout;
import java.awt.Insets;
import java.awt.Toolkit;
import java.awt.datatransfer.Clipboard;
import java.awt.datatransfer.StringSelection;
import java.awt.datatransfer.Transferable;
import java.awt.event.KeyEvent;
import java.io.IOException;
import java.io.Reader;
import java.io.Writer;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Properties;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.function.BooleanSupplier;
import java.util.function.Function;
import java.util.function.Predicate;
import java.util.function.Supplier;
import java.util.stream.IntStream;
import javax.swing.AbstractCellEditor;
import javax.swing.BorderFactory;
import javax.swing.ButtonGroup;
import javax.swing.DefaultComboBoxModel;
import javax.swing.JButton;
import javax.swing.JComboBox;
import javax.swing.JComponent;
import javax.swing.JDialog;
import javax.swing.JFrame;
import javax.swing.JLabel;
import javax.swing.JMenuItem;
import javax.swing.JPanel;
import javax.swing.JPasswordField;
import javax.swing.JPopupMenu;
import javax.swing.JScrollPane;
import javax.swing.JTable;
import javax.swing.JTextField;
import javax.swing.JToggleButton;
import javax.swing.KeyStroke;
import javax.swing.ListSelectionModel;
import javax.swing.SwingUtilities;
import javax.swing.Timer;
import javax.swing.TransferHandler;
import javax.swing.table.AbstractTableModel;
import javax.swing.table.DefaultTableCellRenderer;
import javax.swing.table.TableCellEditor;
import javax.swing.table.TableCellRenderer;

/**
 * The launcher's window (docs/launcher-tunnel.md §3.1, its layout the user's): a tab a realm and a search by name, the
 * realm's characters under it, each with its world there (its file, written at once when chosen) and where it is
 * online, a world set for all of them shown or the selected ones at once, the client, its Folder and Play; the account
 * menu with the settings (the machine token, each realm's port). Signed out, the sign-in screen alone ({@link
 * SignInScreen}), its code waiting for approval, above the status line. The tunnel, the sign-in and the website's poll are
 * the native fastrsc-cli's, run as a child ({@link CliTunnel}), whose state the window shows. Every install runs on one
 * worker thread; the window is changed on Swing's.
 */
final class Window {

    private final SiteApi api;
    private final Places places;
    private final Opener opener;
    private final List<byte[]> trusted;
    /** The Java the clients run on in place of the release's runtime; null for none. */
    private final Path clientJava;
    /** The options fastrsc-cli is run with: the website, the home folder. */
    private final List<String> cliOptions;
    private final MachineToken token;
    private final Characters characters;
    /** The tunnel, once the start has installed it; its state, what the window shows. */
    private volatile CliTunnel cli;
    private volatile CliTunnel.State state = CliTunnel.State.NONE;
    /** The state the window shows now; null before the first. */
    private CliTunnel.State applied;
    /** The start's last state whose website read failed: a Retry waits for a later one. */
    private long failedStart = -1;
    private final ExecutorService work = Executors.newSingleThreadExecutor(r -> {
        Thread t = new Thread(r, "launcher-work");
        t.setDaemon(true);
        return t;
    });

    private final JFrame frame = new JFrame("FastRSC");
    private final JButton account = new JButton("Sign in");
    private final JButton update = new JButton("Restart to update");
    private final JPanel tabs = Theme.segments(new GridLayout(1, 0, 2, 0));
    private final ButtonGroup tabGroup = new ButtonGroup();
    private final Rows rows = new Rows();
    private final JTable table = new JTable(rows);
    private final JComboBox<Release.Client> clientBox = new JComboBox<>();
    /** The realm's characters whose name holds it, the only ones the table shows. */
    private final JTextField search = new JTextField();
    /** The world Set all and Set selected write. */
    private final JComboBox<Choice> worldBox = new JComboBox<>();
    private final JButton setAll = new JButton("Set all");
    private final JButton setSelected = new JButton("Set selected");
    private final JButton play = new JButton("Play");
    private final JButton folderButton = new JButton("Folder");
    private final JLabel status = new JLabel(" ");
    /** What a client of the user's own connects with, shown while Custom is the client. */
    private final JPanel custom = Theme.clear(new JPanel(new GridBagLayout()));
    private final Map<String, JComponent> customValues = new LinkedHashMap<>();
    private final Map<String, String> customFull = new java.util.concurrent.ConcurrentHashMap<>();
    /** An install's bar, at the status line's right; hidden, it keeps its room. */
    private final Bar bar = new Bar(BarMotion.hidden(System.currentTimeMillis()));
    /** The characters signed in; signed out, the sign-in screen. */
    private final JPanel center = new JPanel(new CardLayout());
    private final SignInScreen signInScreen;
    /** The Client row, its Folder and Play: signed in only. */
    private final JPanel actions = Theme.clear(new JPanel(new BorderLayout()));

    /** What the status line says of the tunnel's last end; null while it runs. */
    private String cliFailure;
    /** Restart to update is under way: the tunnel stopped for the new launcher. */
    private boolean restarting;
    private String realm;
    private Release release;
    private final Properties settings = new Properties();
    private final Remembered remembered = new Remembered(settings);
    /** The table's selection is being put back after its rows changed, which no click asked for. */
    private boolean restoring;
    /** The client list is being filled, which no click asked for. */
    private boolean fillingClients;
    /**
     * The first row is selected only for want of the remembered character (the search hides it, or it is gone): the
     * remembered one is selected again once it shows.
     */
    private boolean firstRowStandsIn = true;
    private final Function<Map<String, String>, Process> restart;
    private final BooleanSupplier relaunch;
    /** The launcher's own arguments, which a package updated as a whole is started with again. */
    private final String[] args;
    /** What the start has to say once the window shows; null for nothing. */
    private volatile String note;

    /**
     * {@code restart} starts the newer launcher just installed, the environment given added to its own, its process when
     * it did, and this one then ends ({@link Updater#restart}); {@code relaunch} starts this launcher again, as a fresh start ({@link Updater#relaunch}).
     * {@code args} are the launcher's own, which a package updated as a whole starts with again ({@link Packages}).
     */
    Window(SiteApi api, Places places, List<byte[]> trusted, Path clientJava, List<String> cliOptions, MachineToken token,
            Function<Map<String, String>, Process> restart, BooleanSupplier relaunch, String[] args) {
        this.api = api;
        this.restart = restart;
        this.relaunch = relaunch;
        this.args = args.clone();
        this.places = places;
        this.opener = Opener.of(places.os());
        this.trusted = trusted;
        this.clientJava = clientJava;
        this.cliOptions = List.copyOf(cliOptions);
        this.token = token;
        this.characters = new Characters(places.folders());
        URI link = api.at("/link");
        this.signInScreen = new SignInScreen(link.getHost() + (link.getPort() == -1 ? "" : ":" + link.getPort()) + link.getPath(),
                this::openLinkPage, Toolkit.getDefaultToolkit()::getSystemClipboard);
        loadSettings();
        realm = remembered.realm();
    }

    /**
     * The look installed and the splash shown, on Swing's thread; the window shown once the start is done ({@link
     * #prepare}).
     */
    static void open(SiteApi api, Places places, List<byte[]> trusted, Path clientJava, List<String> cliOptions,
            MachineToken token, Function<Map<String, String>, Process> restart, BooleanSupplier relaunch, String[] args) {
        SwingUtilities.invokeLater(() -> {
            if (!Theme.install()) {
                try {
                    javax.swing.UIManager.setLookAndFeel(javax.swing.UIManager.getSystemLookAndFeelClassName());
                } catch (ReflectiveOperationException | javax.swing.UnsupportedLookAndFeelException e) {
                    // the default look stays
                }
            }
            Window w = new Window(api, places, trusted, clientJava, cliOptions, token, restart, relaunch, args);
            Splash[] splash = new Splash[1];
            splash[0] = new Splash(() -> w.work.submit(() -> w.prepare(splash[0])), System.getenv(Updater.SPLASH));
            splash[0].show();
            w.work.submit(() -> w.prepare(splash[0]));
        });
    }

    /**
     * Each of this launcher's windows shown, raised and focused (its splash, or the window): asked by a second start
     * ({@link Instance#holdWindow}). A window hidden, to a tray too, is shown again.
     */
    static void raise() {
        for (java.awt.Frame f : java.awt.Frame.getFrames()) {
            if (f.isDisplayable()) {
                f.setVisible(true);
                f.setExtendedState(f.getExtendedState() & ~java.awt.Frame.ICONIFIED);
                f.toFront();
                f.requestFocus();
            }
        }
    }

    void show() {
        JPanel top = new JPanel(new BorderLayout(12, 0));
        top.setBackground(Theme.SURFACE);
        top.setBorder(BorderFactory.createCompoundBorder(BorderFactory.createMatteBorder(0, 0, 1, 0, Theme.LINE),
                BorderFactory.createEmptyBorder(8, 20, 8, 16)));
        JLabel brand = Brand.wordmark(18f, JLabel.LEADING);
        top.add(brand, BorderLayout.WEST);
        // The website account's name, the server's text: never Swing's HTML.
        account.putClientProperty("html.disable", Boolean.TRUE);
        JPanel accountRow = Theme.clear(new JPanel(new GridBagLayout()));
        update.setVisible(false);
        update.addActionListener(e -> restartToUpdate());
        GridBagConstraints gap = new GridBagConstraints();
        gap.insets = new Insets(0, 0, 0, 8);
        accountRow.add(update, gap);
        accountRow.add(account);
        top.add(accountRow, BorderLayout.EAST);
        // The bar's height whether the account's button shows or not.
        top.add(javax.swing.Box.createVerticalStrut(account.getPreferredSize().height), BorderLayout.CENTER);

        table.setRowHeight(36);
        table.setShowGrid(false);
        table.setShowHorizontalLines(true);
        table.setIntercellSpacing(new Dimension(0, 1));
        table.setSelectionMode(ListSelectionModel.MULTIPLE_INTERVAL_SELECTION);
        table.setFillsViewportHeight(true);
        table.getTableHeader().setReorderingAllowed(false);
        table.getTableHeader().setResizingAllowed(false);
        table.putClientProperty("terminateEditOnFocusLost", Boolean.TRUE);
        table.setTransferHandler(namesOnCopy());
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

        JPanel list = Theme.clear(new JPanel(new BorderLayout(0, 12)));
        JPanel tabRow = Theme.clear(new JPanel(new BorderLayout(12, 0)));
        JPanel tabHolder = Theme.clear(new JPanel(new FlowLayout(FlowLayout.LEFT, 0, 0)));
        tabHolder.add(tabs);
        tabRow.add(tabHolder, BorderLayout.WEST);
        search.putClientProperty("JTextField.placeholderText", "Search");
        search.setPreferredSize(new Dimension(180, 30));
        JPanel searchHolder = Theme.clear(new JPanel(new GridBagLayout()));
        searchHolder.add(search);
        tabRow.add(searchHolder, BorderLayout.EAST);
        list.add(tabRow, BorderLayout.NORTH);
        list.add(new JScrollPane(table), BorderLayout.CENTER);
        JPanel worlds = Theme.clear(new JPanel(new FlowLayout(FlowLayout.LEFT, 8, 0)));
        worldBox.setPreferredSize(new Dimension(180, 32));
        setAll.setPreferredSize(new Dimension(setAll.getPreferredSize().width, 32));
        setSelected.setPreferredSize(new Dimension(setSelected.getPreferredSize().width, 32));
        worlds.add(worldBox);
        worlds.add(clickOnly(setSelected));
        worlds.add(clickOnly(setAll));
        buildCustom(custom, customValues, customFull, Toolkit.getDefaultToolkit()::getSystemClipboard);
        JPanel under = Theme.clear(new JPanel(new BorderLayout()));
        under.add(worlds, BorderLayout.NORTH);
        under.add(custom, BorderLayout.CENTER);
        list.add(under, BorderLayout.SOUTH);
        center.setOpaque(false);
        center.add(list, LIST);
        center.add(signInScreen.panel, SIGN_IN);

        JPanel left = Theme.clear(new JPanel(new FlowLayout(FlowLayout.LEFT, 8, 0)));
        JLabel clientLabel = new JLabel("Client");
        clientLabel.setForeground(Theme.TEXT_2);
        clientBox.setPreferredSize(new Dimension(180, 32));
        folderButton.setPreferredSize(new Dimension(folderButton.getPreferredSize().width, 32));
        play.setPreferredSize(new Dimension(96, 32));
        left.add(clientLabel);
        left.add(clientBox);
        left.add(clickOnly(folderButton));
        actions.add(left, BorderLayout.WEST);
        actions.add(clickOnly(play), BorderLayout.EAST);
        status.setForeground(Theme.TEXT_2);
        JPanel statusRow = Theme.clear(new JPanel(new StatusRow(status, bar)));
        statusRow.add(status);
        statusRow.add(bar);
        bar.onShown(() -> {
            statusRow.revalidate();
            statusRow.repaint();
        });
        JPanel foot = Theme.clear(new JPanel(new BorderLayout(0, 10)));
        foot.setBorder(BorderFactory.createEmptyBorder(16, 0, 0, 0));
        foot.add(actions, BorderLayout.NORTH);
        foot.add(statusRow, BorderLayout.CENTER);

        JPanel card = Theme.card(new BorderLayout());
        card.setBorder(BorderFactory.createEmptyBorder(16, 16, 16, 16));
        card.add(center, BorderLayout.CENTER);
        card.add(foot, BorderLayout.SOUTH);
        JPanel page = new JPanel(new BorderLayout());
        page.setBackground(Theme.SURFACE);
        page.setBorder(BorderFactory.createEmptyBorder(16, 16, 16, 16));
        page.add(card, BorderLayout.CENTER);

        frame.setDefaultCloseOperation(JFrame.EXIT_ON_CLOSE);
        Brand.icon(frame);
        frame.getContentPane().setBackground(Theme.SURFACE);
        frame.getContentPane().add(top, BorderLayout.NORTH);
        frame.getContentPane().add(page, BorderLayout.CENTER);
        frame.setMinimumSize(new Dimension(620, 420));
        frame.setSize(760, 520);
        frame.setLocationRelativeTo(null);

        account.addActionListener(e -> {
            if (state.signedIn()) {
                accountMenu();
            }
        });
        play.addActionListener(e -> play());
        clientBox.addActionListener(e -> {
            if (!fillingClients && realm != null && clientBox.getSelectedItem() instanceof Release.Client c
                    && remembered.client(realm, c.id())) {
                saveSettings();
            }
            showCustom();
        });
        table.getSelectionModel().addListSelectionListener(e -> {
            if (!restoring && !e.getValueIsAdjusting()) {
                firstRowStandsIn = false;
                if (current() >= 0 && remembered.character(rows.name(current()))) {
                    saveSettings();
                }
            }
            showCustom();
        });
        enableOnSelection(table, setSelected, () -> restoring);
        search.getDocument().addDocumentListener(new javax.swing.event.DocumentListener() {
            @Override
            public void insertUpdate(javax.swing.event.DocumentEvent e) {
                showDirectory();
            }

            @Override
            public void removeUpdate(javax.swing.event.DocumentEvent e) {
                showDirectory();
            }

            @Override
            public void changedUpdate(javax.swing.event.DocumentEvent e) {
                showDirectory();
            }
        });
        worldBox.setRenderer(text(c -> c == null ? "" : c.shown()));
        setAll.addActionListener(e -> {
            if (worldBox.getSelectedItem() instanceof Choice c) {
                setAllIfConfirmed(rows.getRowCount(), c, this::confirm, () -> setWorlds(IntStream.range(0, table.getRowCount()).toArray()));
            }
        });
        setSelected.addActionListener(e -> setWorlds(table.getSelectedRows()));
        folderButton.addActionListener(e -> openFolder());
        showSignedIn();
        showDirectory();
        showClients();
        frame.setVisible(true);
        // Nothing focused until the keyboard is used, as on the site: no ring on the first control.
        frame.getRootPane().setFocusable(true);
        frame.getRootPane().requestFocusInWindow();
        if (note != null) {
            fail(note);
        }
        apply(state);
        new Timer(RELEASE_CHECK_MS, e -> work.submit(this::checkForUpdate)).start();
        watchFiles();
    }

    /** How often an open window looks for a later release. */
    static final int RELEASE_CHECK_MS = Integer.getInteger("fastrsc.launcher.releaseCheckSeconds", 600) * 1000;

    // ---- on the worker ----

    /**
     * The start, behind the splash: the latest release taken, and a newer launcher installed and handed over to; the
     * runtimes the release's clients run on installed; the tunnel started (fastrsc-cli, installed first where the launcher
     * came without one), which reads the website, binds the realms' ports and signs in. Then the window, with all of it
     * shown. What fails stays on the splash with Retry: a launcher that cannot check its release goes no further, since an
     * older one is never played.
     */
    private void prepare(Splash splash) {
        note = null;
        Release r;
        try {
            r = Updater.take(api, trusted, places);
        } catch (IOException | Release.Refused e) {
            splash.fail("No release of the launcher could be read: " + e.getMessage());
            return;
        }
        if (Main.isSourceBuild()) {
            System.out.println(Updater.sourceBuildLine(r));
        }
        String newer = Updater.updateAtStart(r, Main.VERSION, places.os(), places.arch());
        Packages.Package pkg = newer == null ? null : Packages.current();
        // A release that names no file for the package (one made before packages updated whole) is taken as the jar's.
        if (pkg != null && (pkg.kind().equals(Packages.FLATPAK) || Packages.file(r, pkg, places.os(), places.arch()) != null)) {
            updatePackage(r, pkg, newer, splash);
            return;
        }
        if (newer != null) {
            Installer.Progress bar = splash.task("Updating to " + newer + "…", Updater.downloads(r, Main.VERSION, places));
            try {
                if (Updater.install(r, Main.VERSION, places, new Installer(api, places.clients(), bar)) && handOver(splash)) {
                    System.exit(0);
                }
                splash.fail("The launcher " + newer + " could not be started.");
            } catch (IOException e) {
                splash.fail("The launcher " + newer + " could not be installed: " + e.getMessage());
            }
            return;
        }
        try {
            installRuntimes(r, splash);
        } catch (IOException e) {
            splash.fail("The runtime could not be installed: " + e.getMessage());
            return;
        }
        if (cli == null) {
            Path program;
            try {
                program = nativeCli(r, splash);
            } catch (IOException e) {
                splash.fail("fastrsc-cli could not be installed: " + e.getMessage());
                return;
            }
            cli = new CliTunnel(program, cliOptions, places.data(), places.logs().resolve("fastrsc-cli.log"), new CliTunnel.Listener() {
                @Override
                public void state(CliTunnel.State s) {
                    state = s;
                    SwingUtilities.invokeLater(() -> {
                        if (applied != null) {
                            apply(s);
                        }
                    });
                }

                @Override
                public void ended(String why) {
                    SwingUtilities.invokeLater(() -> {
                        cliFailure = "The tunnel stopped (" + why + "); starting it again…";
                        fail(cliFailure);
                    });
                }
            });
            cli.start();
        }
        splash.busy();
        release = r;
        CliTunnel.State s;
        try {
            s = cli.awaitStart(failedStart, START_WAIT);
        } catch (InterruptedException e) {
            return;
        }
        if (s == null) {
            String why = cli.lastError();
            splash.fail("The tunnel did not start" + (why == null ? "." : ": " + why));
            return;
        }
        if (!s.started()) {
            failedStart = s.version();
            splash.fail(s.siteFailure());
            return;
        }
        note = s.portFailure();
        splash.settle(400);
        SwingUtilities.invokeLater(() -> {
            splash.close();
            show();
        });
    }

    /** The longest the start waits for the tunnel's first word from the website, which rides out a restart of it. */
    static final Duration START_WAIT = Duration.ofSeconds(90);

    /**
     * The native fastrsc-cli this launcher runs: the one it came with ({@link CliTunnel#bundled}), else the release's for
     * this system, installed into the data folder as the runtimes are. A source build runs only its own.
     */
    private Path nativeCli(Release r, Splash splash) throws IOException {
        Path own = CliTunnel.bundled(CliTunnel.ownLocation(), places.os(), Main.isSourceBuild());
        if (own != null) {
            return own;
        }
        if (Main.isSourceBuild()) {
            throw new IOException("a source build runs the tree's own, which ./gradlew :launcher:jar builds");
        }
        Release.Launcher l = r.launcher();
        Release.Artifact a = null;
        for (Release.Artifact n : l == null ? List.<Release.Artifact>of() : l.natives()) {
            if (n.fits(places.os(), places.arch())) {
                a = n;
            }
        }
        if (a == null) {
            throw new IOException("the release has none for " + places.os() + "-" + places.arch());
        }
        Path natives = places.data().resolve("cli");
        String name = CliTunnel.programName(places.os());
        Installer.Progress bar = Installer.installed(Installer.nativeDir(a, natives), a) ? Installer.Progress.NONE
                : splash.task("Installing fastrsc-cli…", List.of(a));
        return new Installer(api, places.clients(), bar).installNative(a, natives, name);
    }

    /**
     * The package this launcher runs from updated as a whole to {@code newer} (docs/launcher.md §6.9), behind the splash:
     * a macOS app swapped for the release's and its program started with this launcher's arguments, its splash going on
     * from this one's; the Windows installer's install upgraded by the release's installer, which ends this launcher and
     * starts the new one. Inside the Flatpak the splash says how to update it. What fails stays on the splash. Taken
     * only when the release names the package's file.
     */
    private void updatePackage(Release r, Packages.Package pkg, String newer, Splash splash) {
        String advice = Packages.advice(pkg, newer);
        if (advice != null) {
            splash.fail(advice);
            return;
        }
        Release.Artifact a = Packages.file(r, pkg, places.os(), places.arch());
        Installer.Progress bar = splash.task("Updating to " + newer + "…", List.of(a));
        try {
            if (pkg.kind().equals(Release.Package.MACOS_APP)) {
                Path old = Packages.updateApp(api, a, pkg.path(), bar);
                Path state = splash.handOver(places.data().resolve("launcher"));
                Process next = Updater.start(Packages.appCommand(pkg.path(), args), Main.VERSION,
                        state == null ? Map.of() : Map.of(Updater.SPLASH, state.toString()));
                if (next == null) {
                    Packages.deleteLeftover(old);
                    splash.fail("The launcher " + newer + " could not be started.");
                    return;
                }
                Splash.awaitTaken(state, next);
                Packages.deleteLeftover(old);
                System.exit(0);
            }
            Path exe = Packages.installer(api, a, places.data().resolve("launcher/installer"), bar);
            Path log = places.data().resolve("launcher/installer/install.log");
            Process p = new ProcessBuilder(Packages.installerCommand(exe, log)).start();
            // The installer ends this launcher before it replaces a file, and starts the new one once done.
            int status = p.waitFor();
            if (status == 0) {
                System.exit(0);
            }
            splash.fail("The installer of " + newer + " exited with " + status + " (" + log + ").");
        } catch (IOException e) {
            splash.fail("The launcher " + newer + " could not be installed: " + e.getMessage());
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
    }

    /**
     * The newer launcher just installed started, its splash going on from this one's, which stays until it is shown
     * ({@link Splash#handOver}); true when it started.
     */
    private boolean handOver(Splash splash) {
        Path state = splash.handOver(places.data().resolve("launcher"));
        Process next = restart.apply(state == null ? Map.of() : Map.of(Updater.SPLASH, state.toString()));
        if (next == null) {
            try {
                if (state != null) {
                    Files.deleteIfExists(state);
                }
            } catch (IOException e) {
                // a dot-file in the data folder, which nothing reads
            }
            return false;
        }
        Splash.awaitTaken(state, next);
        return true;
    }

    /** The runtime each of {@code r}'s clients runs on, for this system, installed: none with {@code --client-java}. */
    private void installRuntimes(Release r, Splash splash) throws IOException {
        if (clientJava != null) {
            return;
        }
        Path runtimes = places.data().resolve("runtimes");
        java.util.Map<String, Release.Runtime> needed = new java.util.LinkedHashMap<>();
        for (Release.Client c : r.clients()) {
            Release.Runtime rt = c.runtime() == null ? null : r.runtime(c.runtime(), places.os(), places.arch());
            if (rt != null) {
                needed.putIfAbsent(rt.id(), rt);
            }
        }
        List<Release.Artifact> downloads = needed.values().stream()
                .filter(rt -> !Installer.installed(Installer.runtimeDir(rt, runtimes), rt.artifact())).map(Release.Runtime::artifact).toList();
        Installer installer = new Installer(api, places.clients(),
                downloads.isEmpty() ? Installer.Progress.NONE : splash.task("Installing the runtime…", downloads));
        for (Release.Runtime rt : needed.values()) {
            installer.installRuntime(rt, runtimes);
        }
    }

    /** Each realm's port bound again by the tunnel, as the settings now say. */
    private void listen() {
        try {
            String failed = cli.rebind().portFailure();
            if (failed != null) {
                fail(failed);
            }
        } catch (IOException e) {
            fail("The ports could not be bound: " + e.getMessage());
        }
    }

    /** Each realm's port as set, by realm. */
    private Map<String, Integer> ports() {
        return ports(settings, state.directory().realms());
    }

    /** The first realm's port: the stock clients' own (upstream's {@code server_port}), so they need no setting. */
    static final int FIRST_PORT = 43594;

    /** Each realm's port: the settings' {@code port.<realm>}, else its default ({@link #defaultPorts}). */
    static Map<String, Integer> ports(Properties settings, List<SiteApi.Realm> realms) {
        Map<String, Integer> out = new LinkedHashMap<>();
        defaultPorts(realms).forEach((realm, port) -> {
            String v = settings.getProperty("port." + realm, String.valueOf(port)).strip();
            try {
                out.put(realm, Integer.parseInt(v));
            } catch (NumberFormatException e) {
                out.put(realm, port);
            }
        });
        return out;
    }

    /**
     * The default port of each realm: from {@link #FIRST_PORT} on, the realms whose worlds take the authentic clients
     * first, then the rest, each in the site's order.
     */
    static Map<String, Integer> defaultPorts(List<SiteApi.Realm> realms) {
        Map<String, Integer> out = new LinkedHashMap<>();
        int next = FIRST_PORT;
        for (boolean authentic : new boolean[] {true, false}) {
            for (SiteApi.Realm r : realms) {
                if (r.authentic() == authentic) {
                    out.put(r.key().toLowerCase(Locale.ROOT), next++);
                }
            }
        }
        return out;
    }

    /** A later release looked for: Restart to update shown when there is one. The window never restarts by itself. */
    private void checkForUpdate() {
        try {
            Release latest = Updater.fetch(api, trusted, places);
            if (Updater.offersRestart(release, latest)) {
                SwingUtilities.invokeLater(() -> update.setVisible(true));
            }
        } catch (IOException | Release.Refused e) {
            // the next check
        }
    }

    /**
     * This launcher started again, its ports let go first so the new one binds them, and this one ended; its start
     * installs the update. Pressed only while no game is connected through it, as its end cuts each. A tunnel attached to
     * runs on, the new window attaching to it, and updates itself at its own next start.
     */
    private void restartToUpdate() {
        update.setEnabled(false);
        if (!cli.attached() && state.games() > 0) {
            return;
        }
        restarting = true;
        work.submit(() -> {
            cli.stop();
            if (relaunch.getAsBoolean()) {
                System.exit(0);
            }
            cli.resume();
            fail("The launcher could not be started again.");
            SwingUtilities.invokeLater(() -> {
                restarting = false;
                update.setEnabled(true);
            });
        });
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
        Installer installer = new Installer(api, places.clients());
        Path runtimes = places.data().resolve("runtimes");
        if (installer.installed(rt, runtimes)) {
            return installer.installRuntime(rt, runtimes);
        }
        String before = shown();
        say("Installing the runtime…");
        try {
            return new Installer(api, places.clients(), bar.task(List.of(rt.artifact()))).installRuntime(rt, runtimes);
        } finally {
            bar.idle();
            say(before);
        }
    }

    /** The status line's text, once what was said before is shown. */
    private String shown() {
        String[] text = {" "};
        try {
            SwingUtilities.invokeAndWait(() -> text[0] = status.getText());
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        } catch (java.lang.reflect.InvocationTargetException e) {
            throw new IllegalStateException(e.getCause());
        }
        return text[0];
    }

    private static final String SIGNED_IN = "Signed in.";

    /** The sign-in's page. */
    private void openLinkPage() {
        URI link = api.at("/link");
        browse(link, "Open " + link + " in your browser.");
    }

    private void signOut() {
        work.submit(() -> {
            try {
                cli.signOut();
                say(" ");
            } catch (IOException e) {
                fail("Not signed out: " + e.getMessage());
            }
        });
    }

    /**
     * {@code uri} opened on a thread of its own, since an opener may take seconds and this is called from Swing's thread
     * and the work executor alike; {@code unopened} said if nothing took it.
     */
    private void browse(URI uri, String unopened) {
        Thread.ofPlatform().daemon().name("launcher-browse").start(() -> {
            if (!opener.open(uri)) {
                say(unopened);
            }
        });
    }

    private void play() {
        int row = current();
        String name = row < 0 ? null : rows.name(row);
        Release.Client client = (Release.Client) clientBox.getSelectedItem();
        Release r = release;
        String at = realm;
        if (client == CUSTOM) {
            return;
        }
        if (!state.signedIn() || name == null || client == null || r == null || at == null) {
            say(!state.signedIn() ? "Sign in first." : r == null ? "No release of the clients." : "Pick a character.");
            return;
        }
        int port = state.port(at);
        if (port == 0) {
            fail(cap(at) + " has no port: see Settings.");
            return;
        }
        play.setEnabled(false);
        say("Starting " + client.name() + "…");
        work.submit(() -> {
            try {
                Path dir = install(client);
                if (dir == null) {
                    return;
                }
                Path java = runtimeFor(client, r);
                boolean windows = places.os().equals("windows");
                Path folder = Launch.folder(client, dir, java, places.folders(at), setup(client, at, port, name), windows);
                if (client.byHand()) {
                    String run = Launch.runScript(client, windows);
                    say(client.name() + " is ready in " + folder + ": run " + run + " there.");
                    browse(folder.toUri(), client.name() + " is ready in " + folder + ", which could not be opened: run " + run
                            + " there.");
                    return;
                }
                Path log = places.logs().resolve(client.id() + "-" + at + "-" + name + ".log");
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
        Installer installer = new Installer(api, places.clients());
        if (installer.installed(client, a)) {
            return installer.install(client, a);
        }
        String before = shown();
        say("Installing " + client.name() + "…");
        try {
            return new Installer(api, places.clients(), bar.task(List.of(a))).install(client, a);
        } finally {
            bar.idle();
            say(before);
        }
    }

    /**
     * What {@code client}'s folder in {@code realm}'s is made for: the token, the realm's port, the user's characters in
     * that realm, the one played.
     */
    private ClientConfigs.Setup setup(Release.Client client, String realm, int port, String played) {
        return ClientConfigs.Setup.of(state.directory(), realm, token.token(), port, played, LoginKey.LAUNCHER.exponent(),
                LoginKey.LAUNCHER.modulus());
    }

    /**
     * The client's folder in the realm's in {@code ~/FastRSC}, readied as Play readies it, opened; {@code ~/FastRSC} for
     * Custom or no realm.
     */
    private void openFolder() {
        Release.Client client = (Release.Client) clientBox.getSelectedItem();
        String at = realm;
        if (client == CUSTOM || at == null) {
            work.submit(() -> {
                try {
                    Path folders = Files.createDirectories(places.folders());
                    browse(folders.toUri(), "Open " + folders + " in your file manager.");
                } catch (IOException e) {
                    fail(places.folders() + " could not be made: " + e.getMessage());
                }
            });
            return;
        }
        Release r = release;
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
                Path folder = Launch.folder(client, dir, runtimeFor(client, r), places.folders(at),
                        setup(client, at, state.port(at), null), places.os().equals("windows"));
                say(client.name() + "'s folder: " + folder);
                browse(folder.toUri(), "Open " + folder + " in your file manager.");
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

    /** Each realm's characters' folder watched: files changed by anything else show once the changes settle. */
    private void watchFiles() {
        Thread t = new Thread(() -> {
            try {
                characters.watch(() -> state.directory().realmKeys(), () -> SwingUtilities.invokeLater(this::showDirectory));
            } catch (IOException | InterruptedException | RuntimeException e) {
                // the poll shows the files every 5 s still
            }
        }, "watch characters");
        t.setDaemon(true);
        t.start();
    }

    // ---- on Swing's thread ----

    /**
     * The tunnel's state shown: its sign-in (the code, or what failed), the website's failures said until it is read
     * again, Restart to update while no game is connected, and the directory.
     */
    private void apply(CliTunnel.State s) {
        CliTunnel.State was = applied == null ? CliTunnel.State.NONE : applied;
        boolean first = applied == null;
        applied = s;
        if (cliFailure != null) {
            clear(cliFailure);
            cliFailure = null;
        }
        if (!s.signedIn()) {
            if (s.code() != null && !s.code().equals(was.code())) {
                signInScreen.showCode(s.code());
                clear(was.signInFailure());
            }
            if (s.signInFailure() != null && !s.signInFailure().equals(was.signInFailure())) {
                if (s.code() == null) {
                    signInScreen.showWaiting();
                }
                fail(s.signInFailure());
            }
        }
        if (s.signedIn() && !was.signedIn() && !first) {
            say(SIGNED_IN);
        } else if (!s.signedIn() && was.signedIn()) {
            clear(SIGNED_IN);
        }
        if (s.siteFailure() != null && !s.siteFailure().equals(was.siteFailure())) {
            fail(s.siteFailure());
        } else if (s.siteFailure() == null) {
            clear(was.siteFailure());
        }
        if (!restarting) {
            update.setEnabled(cli.attached() || s.games() == 0);
        }
        showDirectory();
    }

    /** The status line emptied if it says {@code text}. */
    private void clear(String text) {
        if (text != null && status.getText().equals(text)) {
            status.setText(" ");
        }
    }

    private void showSignedIn() {
        boolean in = state.signedIn();
        if (in) {
            SiteApi.Me me = state.directory().me();
            account.setText((me == null ? "Signed in" : me.user()) + " ▾");
        }
        showScreen(in, center, account, actions);
    }

    static final String LIST = "list";
    static final String SIGN_IN = "signin";

    /**
     * {@code center}'s characters signed in, with {@code signedInOnly} (the account's button, the Client row and Play);
     * signed out, its sign-in screen alone, the status line under it kept for what went wrong.
     */
    static void showScreen(boolean signedIn, JPanel center, JComponent... signedInOnly) {
        ((CardLayout) center.getLayout()).show(center, signedIn ? LIST : SIGN_IN);
        for (JComponent c : signedInOnly) {
            c.setVisible(signedIn);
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
        JLabel version = new JLabel(Main.VERSION);
        version.setForeground(Theme.TEXT_3);
        version.setFont(version.getFont().deriveFont(version.getFont().getSize2D() - 2f));
        c.gridx = 0;
        c.anchor = GridBagConstraints.SOUTHWEST;
        p.add(version, c);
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
        Directory d = state.directory();
        List<String> keys = new ArrayList<>();
        for (SiteApi.Realm r : d.realms()) {
            keys.add(r.key().toLowerCase(Locale.ROOT));
        }
        if (!keys.isEmpty() && !keys.contains(realm)) {
            realm = Remembered.pick(keys, remembered.realm());
        }
        if (tabs.getComponentCount() != keys.size()) {
            // The old tabs out of the group too: a group with one selected leaves a new one added to it unselected.
            for (java.awt.Component old : tabs.getComponents()) {
                tabGroup.remove((javax.swing.AbstractButton) old);
            }
            tabs.removeAll();
            for (String k : keys) {
                JToggleButton b = Theme.segment(new JToggleButton(cap(k)));
                b.setPreferredSize(new Dimension(Math.max(96, b.getPreferredSize().width), 26));
                b.setSelected(k.equals(realm));
                b.addActionListener(e -> {
                    realm = k;
                    if (remembered.realm(k)) {
                        saveSettings();
                    }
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
        showRows();
    }

    /**
     * The manifest's clients the realm takes: one whose {@code realms} is empty, every realm; one that names
     * {@code authentic}, a realm whose worlds take the authentic clients.
     */
    private void showClients() {
        boolean authentic = false;
        for (SiteApi.Realm r : state.directory().realms()) {
            if (r.key().equalsIgnoreCase(String.valueOf(realm))) {
                authentic = r.authentic();
            }
        }
        List<Release.Client> offered = new ArrayList<>();
        for (Release.Client c : release == null ? List.<Release.Client>of() : release.clients()) {
            if (c.realms().isEmpty() || authentic && c.realms().contains("authentic")) {
                offered.add(c);
            }
        }
        offered.add(CUSTOM);
        int kept = Remembered.index(offered.stream().map(Release.Client::id).toList(),
                realm == null ? null : remembered.client(realm));
        fillingClients = true;
        try {
            clientBox.removeAllItems();
            offered.forEach(clientBox::addItem);
            clientBox.setSelectedIndex(Math.max(0, kept));
        } finally {
            fillingClients = false;
        }
        showCustom();
    }

    /** The Client list's last entry: a client of the user's own, which the launcher does not start. */
    static final Release.Client CUSTOM = new Release.Client("custom", "Custom", "", null, "", List.of(), List.of(),
            Release.Client.INSTALL, null, false, null, null, null);

    /** The table's rows from the directory and the search: the realm's characters whose name holds it, any case. */
    private void showRows() {
        Directory d = state.directory();
        boolean chosen = !firstRowStandsIn && current() >= 0;
        String lead = chosen ? rows.name(current()) : remembered.character();
        List<String> picked = new ArrayList<>();
        for (int r : chosen ? table.getSelectedRows() : new int[0]) {
            picked.add(rows.name(r));
        }
        ListSelectionModel s = table.getSelectionModel();
        boolean restored;
        restoring = true;
        try {
            rows.show(d, realm, search.getText());
            s.setValueIsAdjusting(true);
            for (String p : picked) {
                int i = Remembered.index(rows.names(), p);
                if (i >= 0) {
                    s.addSelectionInterval(i, i);
                }
            }
            int at = Remembered.index(rows.names(), lead);
            if (at >= 0) {
                s.addSelectionInterval(at, at);
            }
            restored = !chosen && at >= 0;
            if (table.getSelectedRow() >= 0) {
                firstRowStandsIn = false;
            } else if (rows.getRowCount() > 0) {
                s.setSelectionInterval(0, 0);
                firstRowStandsIn = true;
            }
            s.setValueIsAdjusting(false);
        } finally {
            restoring = false;
        }
        if (restored) {
            table.scrollRectToVisible(table.getCellRect(current(), 0, true));
        }
        if (!worldBox.isPopupVisible()) {
            Choice was = (Choice) worldBox.getSelectedItem();
            worldBox.setModel(new DefaultComboBoxModel<>(rows.choices().toArray(new Choice[0])));
            for (int i = 0; i < worldBox.getItemCount(); i++) {
                if (was != null && worldBox.getItemAt(i).value().equals(was.value())) {
                    worldBox.setSelectedIndex(i);
                }
            }
        }
        setAll.setEnabled(rows.getRowCount() > 0);
        setSelected.setEnabled(table.getSelectedRowCount() > 0);
    }

    /**
     * {@code b} left out of the focus by a click, as nothing is focused until the keyboard is used: a button a click
     * disables (Play, Folder) or a refresh disables for a moment (Set selected) would otherwise hand its focus to the next
     * control, the client list. Tab still reaches it.
     */
    static <T extends JButton> T clickOnly(T b) {
        b.setRequestFocusEnabled(false);
        return b;
    }

    /**
     * {@code b} as {@link Theme#link} that {@code open} follows on a click, or on Enter or Space once the keyboard has
     * focused it.
     */
    static JButton link(JButton b, float size, Runnable open) {
        Theme.link(clickOnly(b), size);
        b.getInputMap().put(KeyStroke.getKeyStroke(KeyEvent.VK_ENTER, 0), "pressed");
        b.getInputMap().put(KeyStroke.getKeyStroke(KeyEvent.VK_ENTER, 0, true), "released");
        b.addActionListener(e -> open.run());
        return b;
    }

    /**
     * {@code button} enabled while {@code table} has a row selected, left as it is while the rows are being put back
     * ({@code restoring}), whose end sets it: a refresh never disables it for a moment.
     */
    static void enableOnSelection(JTable table, JButton button, BooleanSupplier restoring) {
        table.getSelectionModel().addListSelectionListener(e -> {
            if (!restoring.getAsBoolean()) {
                button.setEnabled(table.getSelectedRowCount() > 0);
            }
        });
    }

    /** The row whose details show and which Play starts: the selection's lead, else its first row; -1 for none. */
    private int current() {
        int lead = table.getSelectionModel().getLeadSelectionIndex();
        return lead >= 0 && lead < table.getRowCount() && table.isRowSelected(lead) ? lead : table.getSelectedRow();
    }

    /** The world box's choice written for {@code tableRows}. */
    private void setWorlds(int[] tableRows) {
        if (table.isEditing()) {
            table.getCellEditor().cancelCellEditing();
        }
        if (worldBox.getSelectedItem() instanceof Choice c) {
            rows.set(tableRows, c);
        }
    }

    /** Set all's question: how many characters, and the world as the list names it. */
    static String setAllQuestion(int count, Choice c) {
        String world = c.value().equals(Characters.DEFAULT) ? c.shown() : "World " + c.value();
        String who = count == 1 ? "the 1 character" : "all " + String.format(Locale.ROOT, "%,d", count) + " characters";
        return "Set the world of " + who + " shown to " + world + "?";
    }

    /** {@code write} run once {@code ask} says yes to Set all's question; true when it was. */
    static boolean setAllIfConfirmed(int count, Choice c, Predicate<String> ask, Runnable write) {
        if (!ask.test(setAllQuestion(count, c))) {
            return false;
        }
        write.run();
        return true;
    }

    /** {@code question} asked in a small dialog: true for its yes, Set all; Cancel, the default, and Esc say no. */
    private boolean confirm(String question) {
        JDialog d = new JDialog(frame, "Set all", true);
        JPanel p = Theme.card(new BorderLayout(0, 16));
        p.setBorder(BorderFactory.createEmptyBorder(20, 20, 16, 20));
        JLabel q = new JLabel(question);
        q.putClientProperty("html.disable", Boolean.TRUE);
        p.add(q, BorderLayout.CENTER);
        boolean[] yes = {false};
        JButton cancel = new JButton("Cancel");
        cancel.addActionListener(e -> d.dispose());
        JButton set = new JButton("Set all");
        set.addActionListener(e -> {
            yes[0] = true;
            d.dispose();
        });
        JPanel buttons = Theme.clear(new JPanel(new FlowLayout(FlowLayout.RIGHT, 8, 0)));
        buttons.add(cancel);
        buttons.add(set);
        p.add(buttons, BorderLayout.SOUTH);
        d.getRootPane().setDefaultButton(cancel);
        d.getRootPane().registerKeyboardAction(e -> d.dispose(), KeyStroke.getKeyStroke(KeyEvent.VK_ESCAPE, 0),
                JComponent.WHEN_IN_FOCUSED_WINDOW);
        d.getContentPane().add(p);
        d.pack();
        d.setResizable(false);
        d.setLocationRelativeTo(frame);
        d.setVisible(true);
        return yes[0];
    }

    /** {@code names} whose name holds {@code query}, any case, in their order; all of them for a blank one. */
    static List<String> shown(List<String> names, String query) {
        String q = query == null ? "" : query.strip().toLowerCase(Locale.ROOT);
        List<String> out = new ArrayList<>();
        for (String n : names) {
            if (n.toLowerCase(Locale.ROOT).contains(q)) {
                out.add(n);
            }
        }
        return out;
    }

    /** What the status line says of worlds not written ({@link Characters#writeEach}): each character's, and why. */
    static String notWritten(Map<String, String> failed) {
        List<String> each = new ArrayList<>();
        failed.forEach((name, why) -> each.add(name + "'s world could not be written: " + why));
        return String.join("; ", each);
    }

    /**
     * Custom's details in {@code custom}, two to a row, each a label, its value and Copy, which copies its {@code full}
     * value; text on one baseline. Each value's component goes in {@code values}: the password's a field hidden until its
     * eye shows it.
     */
    static void buildCustom(JPanel custom, Map<String, JComponent> values, Map<String, String> full,
            Supplier<Clipboard> clipboard) {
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
                JComponent v;
                if (name.equals("Password")) {
                    JPasswordField f = new JPasswordField(24);
                    f.setEditable(false);
                    f.putClientProperty(FlatClientProperties.STYLE, "showRevealButton: true");
                    v = f;
                } else {
                    v = new JLabel();
                    v.putClientProperty("html.disable", Boolean.TRUE);
                }
                v.setFont(Theme.mono(12f));
                values.put(name, v);
                custom.add(v, c);
                c.gridx++;
                c.weightx = row[row.length - 1].equals(name) ? 1 : 0;
                custom.add(copyButton(() -> full.getOrDefault(name, ""), clipboard), c);
                c.gridx++;
            }
        }
        custom.setVisible(false);
    }

    /** How long a Copy button says Copied. */
    static final int COPIED_MS = 1000;

    /** A borderless Copy: {@code text} put on the clipboard, then Copied said for a moment, the button's width kept. */
    static JButton copyButton(Supplier<String> text, Supplier<Clipboard> clipboard) {
        JButton b = clickOnly(new JButton("Copied"));
        b.putClientProperty("JButton.buttonType", "borderless");
        int wide = b.getPreferredSize().width;
        b.setText("Copy");
        Dimension size = b.getPreferredSize();
        b.setPreferredSize(new Dimension(Math.max(wide, size.width), size.height));
        Timer back = new Timer(COPIED_MS, e -> b.setText("Copy"));
        back.setRepeats(false);
        b.addActionListener(e -> {
            clipboard.get().setContents(new StringSelection(text.get()), null);
            b.setText("Copied");
            back.restart();
        });
        return b;
    }

    /** Copy in the table: the selected characters' names, one a line, in the table's order. */
    static TransferHandler namesOnCopy() {
        return new TransferHandler() {
            @Override
            public int getSourceActions(JComponent c) {
                return COPY;
            }

            @Override
            protected Transferable createTransferable(JComponent c) {
                JTable t = (JTable) c;
                List<String> names = new ArrayList<>();
                for (int r : t.getSelectedRows()) {
                    names.add(String.valueOf(t.getModel().getValueAt(t.convertRowIndexToModel(r), 0)));
                }
                return names.isEmpty() ? null : new StringSelection(String.join("\n", names));
            }
        };
    }

    /** A value shown in full, or, past {@code max} characters, its ends; the password whole. Copy copies it whole. */
    private void showValue(String name, String value, int max) {
        customFull.put(name, value);
        if (customValues.get(name) instanceof JPasswordField f) {
            f.setText(value);
            f.setCaretPosition(0);
        } else if (customValues.get(name) instanceof JLabel l) {
            l.setText(value.length() <= max ? value
                    : value.substring(0, max / 2 - 1) + "…" + value.substring(value.length() - (max / 2 - 1)));
        }
    }

    /**
     * Custom's details, with Custom the client: the realm's port, the selected character, the token, the launcher's key.
     * Play starts nothing then, and Folder opens {@code ~/FastRSC}.
     */
    private void showCustom() {
        boolean on = clientBox.getSelectedItem() == CUSTOM;
        play.setEnabled(!on);
        if (on) {
            int row = current();
            int port = realm == null ? 0 : state.port(realm);
            showValue("Host", ClientConfigs.HOST, 40);
            showValue("Port", port == 0 ? "—" : String.valueOf(port), 40);
            showValue("Username", row < 0 ? "" : rows.name(row), 40);
            showValue("Password", token.token(), 40);
            showValue("RSA exponent", LoginKey.LAUNCHER.exponent().toString(), 40);
            showValue("RSA modulus", LoginKey.LAUNCHER.modulus().toString(), 22);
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

    private synchronized void saveSettings() {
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

        void show(Directory d, String at, String query) {
            names.clear();
            worlds.clear();
            online.clear();
            choices = at == null ? List.of() : Window.choices(d, at);
            if (at != null) {
                for (String n : shown(d.characterNames(at), query)) {
                    names.add(n);
                    String w;
                    try {
                        w = characters.world(n, at);
                    } catch (IOException e) {
                        w = Characters.DEFAULT;
                    }
                    worlds.add(w);
                    Integer on = d.online(n, at);
                    online.add(on == null ? "—" : "world " + on);
                }
            }
            fireTableDataChanged();
        }

        String name(int row) {
            return names.get(row);
        }

        List<String> names() {
            return names;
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
            if (value instanceof Choice c) {
                set(new int[] {row}, c);
            }
        }

        /** {@code c} written to each of {@code rows}' files, every one tried, the ones that failed said. */
        void set(int[] rows, Choice c) {
            if (realm == null || rows.length == 0) {
                return;
            }
            List<String> picked = new ArrayList<>();
            for (int r : rows) {
                worlds.set(r, c.value());
                picked.add(names.get(r));
            }
            Map<String, String> failed = characters.writeEach(picked, realm, c.value());
            if (!failed.isEmpty()) {
                fail(notWritten(failed));
            }
            fireTableRowsUpdated(Arrays.stream(rows).min().getAsInt(), Arrays.stream(rows).max().getAsInt());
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

    /**
     * The status line's row: the line at the left, at its own width, and an install's bar, while shown, taking the rest
     * up to the right edge, centred on the line; the line cut short before the bar is narrower than {@link #MIN_BAR}. The
     * row is always the line's height.
     */
    static final class StatusRow implements java.awt.LayoutManager {
        static final int MIN_BAR = 120;
        static final int GAP = 16;
        static final int BAR_HEIGHT = 4;
        private final JLabel line;
        private final Bar bar;

        StatusRow(JLabel line, Bar bar) {
            this.line = line;
            this.bar = bar;
        }

        @Override
        public void addLayoutComponent(String name, Component comp) {}

        @Override
        public void removeLayoutComponent(Component comp) {}

        @Override
        public Dimension preferredLayoutSize(java.awt.Container parent) {
            Insets in = parent.getInsets();
            return new Dimension(line.getPreferredSize().width + in.left + in.right, line.getPreferredSize().height + in.top + in.bottom);
        }

        @Override
        public Dimension minimumLayoutSize(java.awt.Container parent) {
            Insets in = parent.getInsets();
            return new Dimension(in.left + in.right, line.getPreferredSize().height + in.top + in.bottom);
        }

        @Override
        public void layoutContainer(java.awt.Container parent) {
            Insets in = parent.getInsets();
            int w = parent.getWidth() - in.left - in.right;
            int h = parent.getHeight() - in.top - in.bottom;
            int barWidth = Math.min(w, Math.max(MIN_BAR, w - line.getPreferredSize().width - GAP));
            line.setBounds(in.left, in.top, bar.shown() ? Math.max(0, w - barWidth - GAP) : w, h);
            bar.setBounds(in.left + w - barWidth, in.top + (h - BAR_HEIGHT) / 2, barWidth, BAR_HEIGHT);
        }
    }
}
