package fastrsc.tools.content;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.LinkedHashSet;
import java.util.Set;

/**
 * Ports plugin files and everything they reach: the files themselves and every plugin file they
 * name, by the codemod; the core files the content API takes over whole; and the API's stubs for the
 * rest ({@link Facade}). The plugin files already ported ({@code ported.txt} beside the content source
 * root) are ported again with the new ones, so the output stays a function of the reference tree and
 * the set of files.
 *
 * <p>Usage: {@code Port <reference server dir> <content source root> <api source root> <generated api
 * source root> [plugin files, comma separated]}.
 */
public final class Port {

    private Port() {}

    public static void main(String[] args) throws IOException {
        if (args.length < 4 || args.length > 5) {
            System.err.println("usage: Port <reference server dir> <content src root> <api src root> <generated api src root> [plugin files]");
            System.exit(2);
        }
        Path content = Path.of(args[1]);
        Set<String> files = new LinkedHashSet<>();
        Path ported = content.resolveSibling("ported.txt");
        if (Files.exists(ported)) {
            for (String l : Files.readAllLines(ported)) {
                if (!l.isBlank()) {
                    files.add(l.trim());
                }
            }
        }
        if (args.length == 5 && !args[4].isBlank()) {
            for (String f : args[4].split(",")) {
                files.add(f.trim());
            }
        }
        long start = System.nanoTime();
        Sources sources = new Sources(Path.of(args[0])).load(true);
        CallGraph graph = new CallGraph(sources).build();
        System.out.printf("parsed and graphed in %.0f s%n", (System.nanoTime() - start) / 1e9);
        Codemod codemod = new Codemod(sources, graph);
        for (String k : System.getProperty("port.explain", "").split(";")) {
            if (!k.isBlank()) {
                System.out.println(codemod.explain(k));
            }
        }
        Facade facade = new Facade(sources, codemod, content, Path.of(args[2]), Path.of(args[3]));
        for (String f : files) {
            facade.plugin(f);
        }
        facade.collect();
        facade.write();
        codemod.printReport();
        System.out.printf("done in %.0f s%n", (System.nanoTime() - start) / 1e9);
    }
}
