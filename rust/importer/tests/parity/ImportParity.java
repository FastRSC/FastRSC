import fastrsc.backbone.Database;
import fastrsc.backbone.Deployment;
import fastrsc.backbone.DeploymentConfig;
import fastrsc.backbone.bus.Endpoint;
import fastrsc.backbone.bus.PgBus;
import fastrsc.backbone.importer.ImportCli;
import fastrsc.backbone.importer.ImportPolicy;
import fastrsc.backbone.importer.ImportReport;
import fastrsc.backbone.importer.Importer;
import fastrsc.backbone.importer.NameChooser;
import fastrsc.backbone.importer.UpstreamSchema;
import fastrsc.backbone.importer.WebsiteExport;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Duration;
import java.util.HashSet;
import java.util.List;
import java.util.Set;

/**
 * The Java importer's side of rust/importer/tests/parity.rs, run on the deployment's jar against the Postgres the test
 * started:
 *
 * <ul>
 *   <li>{@code run <deployment.properties> <read at> <steps> <scratch>}: the config's deployment, its realms declared
 *       and shaped as {@code ImportCli} shapes them, and each line of {@code <steps>} imported into it, its fields
 *       separated by tabs: {@code sqlite <file> <server>}, {@code mysql <url> <user> <password> <prefix> <server>} or
 *       {@code website <export.zip> <trusted key file>}. Each report is printed after a line {@code --- <n>}, or the
 *       import's failure as {@code failed}. Names: the old one, then {@code Re<the server's first two letters><account>} once it is refused, then none.
 *   <li>{@code names <file>}: for each line of {@code <file>}, the line, then for each of the eight sets of
 *       {@code canContainMod}, {@code canEqualGlobal} and {@code adminOnly} (in binary order) its rule's code and its
 *       refusal, tab separated.
 * </ul>
 */
public final class ImportParity {

    public static void main(String[] args) throws Exception {
        switch (args[0]) {
            case "run" -> run(Path.of(args[1]), Long.parseLong(args[2]), Path.of(args[3]), Path.of(args[4]));
            case "names" -> names(Path.of(args[1]));
            default -> throw new IllegalArgumentException(args[0]);
        }
    }

    private static void run(Path file, long readAt, Path steps, Path scratch) throws Exception {
        DeploymentConfig config = DeploymentConfig.read(file);
        ImportPolicy policy = ImportPolicy.configured(config.imports(), ImportCli.properties(file));
        Set<String> renamed = new HashSet<>();
        NameChooser names = (c, refused) -> {
            if (refused == null) {
                return c.username();
            }
            if (!renamed.add(c.sourceServer() + " " + c.sourceAccount())) {
                return null;
            }
            return "Re" + c.sourceServer().substring(0, 2) + c.sourceAccount();
        };
        Database db = Database.open(config.database());
        Endpoint.Bus bus = new PgBus(db, Endpoint.Mode.STEPPED, Duration.ofSeconds(1));
        StringBuilder out = new StringBuilder();
        try (Deployment d = new Deployment(db, bus, config.expiry(), config.busRetention())) {
            for (String realm : config.realms()) {
                d.defineRealm(realm);
            }
            Importer importer = new Importer(d, policy, ImportCli.realms(config));
            int n = 0;
            for (String line : Files.readAllLines(steps, StandardCharsets.UTF_8)) {
                if (line.isEmpty()) {
                    continue;
                }
                List<String> a = List.of(line.split("\t", -1));
                out.append("--- ").append(++n).append('\n');
                try {
                    ImportReport report = switch (a.get(0)) {
                        case "sqlite" -> {
                            try (UpstreamSchema src = UpstreamSchema.sqlite(Path.of(a.get(1)))) {
                                yield importer.importAll(src, Importer.Source.database(a.get(2), readAt), names);
                            }
                        }
                        case "mysql" -> {
                            try (UpstreamSchema src = UpstreamSchema.mysql(a.get(1), a.get(2), a.get(3), a.get(4))) {
                                yield importer.importAll(src, Importer.Source.database(a.get(5), readAt), names);
                            }
                        }
                        case "website" -> {
                            try (InputStream in = Files.newInputStream(Path.of(a.get(2)))) {
                                WebsiteExport.Contents contents = WebsiteExport.read(Path.of(a.get(1)),
                                        WebsiteExport.trusting(WebsiteExport.keys(in)));
                                yield WebsiteExport.importInto(importer, contents, scratch, names);
                            }
                        }
                        default -> throw new IllegalArgumentException(a.get(0));
                    };
                    out.append(report);
                } catch (Exception e) {
                    out.append("failed\n");
                }
            }
        }
        System.out.print(out);
    }

    private static void names(Path file) throws Exception {
        StringBuilder out = new StringBuilder();
        for (String name : Files.readAllLines(file, StandardCharsets.UTF_8)) {
            out.append(name);
            for (int bits = 0; bits < 8; bits++) {
                boolean mod = (bits & 4) != 0;
                boolean global = (bits & 2) != 0;
                boolean admin = (bits & 1) != 0;
                out.append('\t').append(Importer.nameRuleCode(name, mod, global, admin)).append('\t')
                        .append(Importer.nameRule(name, mod, global, admin));
            }
            out.append('\n');
        }
        System.out.print(out);
    }
}
