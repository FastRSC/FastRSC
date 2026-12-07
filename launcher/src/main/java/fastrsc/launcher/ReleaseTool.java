package fastrsc.launcher;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.nio.file.StandardOpenOption;
import java.security.GeneralSecurityException;
import java.security.KeyFactory;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.PrivateKey;
import java.security.Signature;
import java.security.spec.PKCS8EncodedKeySpec;
import java.util.ArrayList;
import java.util.Base64;
import java.util.HexFormat;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * Making and signing a release (docs/launcher.md §6.4), on the workstation that holds the private key:
 *
 * <pre>
 * java -cp fastrsc-launcher.jar fastrsc.launcher.ReleaseTool keygen &lt;private key file&gt;
 * java -cp fastrsc-launcher.jar fastrsc.launcher.ReleaseTool public &lt;private key file&gt;
 * java -cp fastrsc-launcher.jar fastrsc.launcher.ReleaseTool spec &lt;release-assets.txt&gt; &lt;dir&gt; &lt;tag&gt;
 * java -cp fastrsc-launcher.jar fastrsc.launcher.ReleaseTool publish &lt;private key file&gt; &lt;spec.json&gt; &lt;dir&gt; --serial &lt;n&gt;
 * java -cp fastrsc-launcher.jar fastrsc.launcher.ReleaseTool publish &lt;private key file&gt; &lt;spec.json&gt; &lt;dir&gt; --previous &lt;release.json&gt;
 * java -cp fastrsc-launcher.jar fastrsc.launcher.ReleaseTool sign &lt;private key file&gt; &lt;release.json&gt;
 * </pre>
 *
 * {@code keygen} writes a new Ed25519 key (PKCS#8, owner-only) and prints its public half, which {@link ReleaseKeys}
 * holds. {@code spec} prints the spec of release {@code tag} whose assets are in {@code dir}: what the launcher's
 * catalog ({@code release-catalog.json}) names, each with its system from the asset list and the launcher's version from
 * its jar; the catalog's launcher {@code natives}, the native {@code fastrsc-cli} builds, and {@code packages}, the
 * packages that update whole, each with its {@code kind}, are named so too. {@code
 * publish} reads a spec, the manifest with each {@code asset}, {@code sha256} and {@code size} replaced by a {@code file} (relative to the spec), copies each file into {@code dir} under its own name, and writes {@code
 * release.json} there with its signature, its serial given: {@code --serial}, or one past the serial of {@code
 * --previous}, the latest release published (docs/launcher.md §6.2). {@code sign} checks a manifest made elsewhere as the launcher reads it and writes {@code release.json.sig}
 * beside it. Nothing prints the private key.
 */
public final class ReleaseTool {

    private ReleaseTool() {}

    public static void main(String[] args) throws Exception {
        if (args.length == 2 && args[0].equals("keygen")) {
            System.out.println(Base64.getEncoder().encodeToString(keygen(Path.of(args[1]))));
        } else if (args.length == 2 && args[0].equals("public")) {
            System.out.println(Base64.getEncoder().encodeToString(publicKey(Path.of(args[1]))));
        } else if (args.length == 3 && args[0].equals("sign")) {
            Path manifest = Path.of(args[2]);
            long serial = sign(Path.of(args[1]), manifest);
            System.out.println("release " + serial + " signed: " + manifest.resolveSibling(Release.SIGNATURE));
        } else if (args.length == 4 && args[0].equals("spec")) {
            System.out.println(Json.write(spec(Path.of(args[1]), Path.of(args[2]), args[3])));
        } else if (args.length == 6 && args[0].equals("publish") && List.of("--serial", "--previous").contains(args[4])) {
            long serial = args[4].equals("--serial") ? Long.parseLong(args[5]) : after(Path.of(args[5]));
            publish(Path.of(args[1]), Path.of(args[2]), Path.of(args[3]), serial);
            System.out.println("release " + serial + " written to " + Path.of(args[3]).resolve(Release.FILE));
        } else {
            System.err.println("usage: ReleaseTool keygen <key> | public <key> | spec <release-assets.txt> <dir> <tag>"
                    + " | publish <key> <spec.json> <dir> (--serial <n> | --previous <release.json>) | sign <key> <release.json>");
            System.exit(2);
        }
    }

    /** A new key at {@code file}, which must not exist; its raw public key. */
    static byte[] keygen(Path file) throws IOException, GeneralSecurityException {
        KeyPair pair = KeyPairGenerator.getInstance("Ed25519").generateKeyPair();
        Files.createDirectories(file.toAbsolutePath().getParent());
        Files.write(file, new byte[0], StandardOpenOption.CREATE_NEW);
        MachineStore.ownerOnly(file, false);
        Files.write(file, pair.getPrivate().getEncoded(), StandardOpenOption.TRUNCATE_EXISTING);
        return Release.raw(pair.getPublic());
    }

    static byte[] publicKey(Path file) throws IOException, GeneralSecurityException {
        byte[] der = Files.readAllBytes(file);
        PrivateKey key = KeyFactory.getInstance("Ed25519").generatePrivate(new PKCS8EncodedKeySpec(der));
        return derivePublic(key);
    }

    /**
     * The public half of {@code key}: an Ed25519 PKCS#8 key (RFC 8410) ends in its 32-byte seed, and the JDK has no call that
     * derives the public key from it, but its key generator draws the seed from the random source it is given.
     */
    private static byte[] derivePublic(PrivateKey key) throws GeneralSecurityException {
        byte[] seed = new byte[32];
        byte[] der = key.getEncoded();
        System.arraycopy(der, der.length - 32, seed, 0, 32);
        KeyPairGenerator g = KeyPairGenerator.getInstance("Ed25519");
        g.initialize(255, new FixedSeed(seed));
        return Release.raw(g.generateKeyPair().getPublic());
    }

    /** A random source that hands out one seed: the JDK's Ed25519 key generator takes its private key from it. */
    private static final class FixedSeed extends java.security.SecureRandom {
        private final byte[] seed;

        FixedSeed(byte[] seed) {
            this.seed = seed.clone();
        }

        @Override
        public void nextBytes(byte[] bytes) {
            System.arraycopy(seed, 0, bytes, 0, Math.min(seed.length, bytes.length));
        }
    }

    static byte[] sign(Path keyFile, byte[] message) throws IOException, GeneralSecurityException {
        PrivateKey key = KeyFactory.getInstance("Ed25519").generatePrivate(new PKCS8EncodedKeySpec(Files.readAllBytes(keyFile)));
        Signature s = Signature.getInstance("Ed25519");
        s.initSign(key);
        s.update(message);
        return s.sign();
    }

    /** The signature file's text for {@code sig} by the key whose public half is {@code publicRaw}. */
    static String signatureFile(byte[] publicRaw, byte[] sig) {
        return Release.SIGNATURE_HEAD + "\nkey " + Release.keyId(publicRaw) + "\n" + Base64.getEncoder().encodeToString(sig) + "\n";
    }

    /**
     * The manifest {@code manifest}, its exact bytes, signed with {@code keyFile} into {@code release.json.sig} beside it,
     * once it reads as a release; its serial.
     */
    static long sign(Path keyFile, Path manifest) throws IOException, GeneralSecurityException {
        byte[] bytes = Files.readAllBytes(manifest);
        if (bytes.length > Release.MAX_BYTES) {
            throw new IllegalArgumentException(manifest + " is larger than the launcher reads");
        }
        Release r = Release.parse(Json.object(new String(bytes, StandardCharsets.UTF_8)));
        String sigText = signatureFile(publicKey(keyFile), sign(keyFile, bytes));
        Path tmp = Files.createTempFile(manifest.toAbsolutePath().getParent(), ".release", ".tmp");
        Files.writeString(tmp, sigText, StandardCharsets.US_ASCII);
        Files.move(tmp, manifest.resolveSibling(Release.SIGNATURE), StandardCopyOption.REPLACE_EXISTING);
        return r.serial();
    }

    /**
     * The spec of release {@code tag} whose files are in {@code dir}, by their asset names: the catalog's launcher,
     * runtimes and clients, each file's system from {@code assetList} ({@code .github/release-assets.txt}: a name, its
     * os and its arch a line, {@code #} comments), the launcher's version from its jar's manifest, each client's the tag.
     * Refused when the catalog names a file that is not listed or not in {@code dir}.
     */
    static Map<String, Object> spec(Path assetList, Path dir, String tag) throws IOException {
        try (var in = ReleaseTool.class.getResourceAsStream("release-catalog.json")) {
            return spec(assetList, dir, tag, Json.object(new String(in.readAllBytes(), StandardCharsets.UTF_8)));
        }
    }

    /** {@link #spec(Path, Path, String)} from {@code catalog} in place of the launcher's own. */
    static Map<String, Object> spec(Path assetList, Path dir, String tag, Map<String, Object> catalog) throws IOException {
        if (!Release.NAME.matcher(tag).matches()) {
            throw new IllegalArgumentException("a tag is a plain name: " + tag);
        }
        Map<String, String[]> listed = new java.util.HashMap<>();
        for (String line : Files.readAllLines(assetList, StandardCharsets.UTF_8)) {
            String[] f = line.strip().split("\\s+");
            if (!line.isBlank() && !line.startsWith("#") && f.length >= 3) {
                listed.put(f[0], new String[] {f[1], f[2]});
            }
        }
        Map<String, Object> out = new LinkedHashMap<>();
        out.put("tag", tag);
        Map<String, Object> l = Json.map(catalog, "launcher");
        Map<String, Object> launcher = file(Json.string(l, "asset"), listed, dir);
        String version;
        try (var jar = new java.util.jar.JarFile(dir.resolve(Json.string(l, "asset")).toFile())) {
            version = jar.getManifest().getMainAttributes().getValue("Implementation-Version");
        }
        if (version == null) {
            throw new IllegalArgumentException(Json.string(l, "asset") + " names no Implementation-Version");
        }
        launcher.put("version", version);
        launcher.put("runtime", l.get("runtime"));
        List<Object> natives = new ArrayList<>();
        for (String asset : Json.strings(l, "natives")) {
            natives.add(file(asset, listed, dir));
        }
        launcher.put("natives", natives);
        List<Object> packages = new ArrayList<>();
        for (Map<String, Object> p : Json.maps(l, "packages")) {
            Map<String, Object> o = file(Json.string(p, "asset"), listed, dir);
            o.put("kind", Json.string(p, "kind"));
            packages.add(o);
        }
        launcher.put("packages", packages);
        out.put("launcher", launcher);
        List<Object> runtimes = new ArrayList<>();
        for (Map<String, Object> r : Json.maps(catalog, "runtimes")) {
            Map<String, Object> o = file(Json.string(r, "asset"), listed, dir);
            o.put("id", Json.string(r, "id"));
            o.put("java", Json.string(r, "java"));
            runtimes.add(o);
        }
        out.put("runtimes", runtimes);
        List<Object> clients = new ArrayList<>();
        for (Map<String, Object> c : Json.maps(catalog, "clients")) {
            Map<String, Object> o = new LinkedHashMap<>();
            o.put("id", Json.string(c, "id"));
            o.put("name", Json.string(c, "name"));
            o.put("version", tag);
            o.put("runtime", c.get("runtime"));
            o.put("main", Json.string(c, "main"));
            o.put("realms", Json.strings(c, "realms"));
            if (c.get("workdir") != null) {
                o.put("workdir", Json.string(c, "workdir"));
            }
            if (c.get("folder") != null) {
                o.put("folder", Json.string(c, "folder"));
            }
            if (Boolean.TRUE.equals(c.get("byHand"))) {
                o.put("byHand", true);
            }
            if (c.get("examples") != null) {
                o.put("examples", Json.string(c, "examples"));
            }
            if (c.get("scripts") != null) {
                o.put("scripts", Json.string(c, "scripts"));
            }
            if (c.get("accounts") != null) {
                o.put("accounts", Json.string(c, "accounts"));
            }
            List<Object> artifacts = new ArrayList<>();
            for (String asset : Json.strings(c, "assets")) {
                artifacts.add(file(asset, listed, dir));
            }
            o.put("artifacts", artifacts);
            clients.add(o);
        }
        out.put("clients", clients);
        return out;
    }

    /** A spec's file: the asset {@code name}, in {@code dir}, with its os and arch as {@code listed}. */
    private static Map<String, Object> file(String name, Map<String, String[]> listed, Path dir) {
        String[] system = listed.get(name);
        if (system == null) {
            throw new IllegalArgumentException(name + " is not in the asset list");
        }
        if (!Files.isRegularFile(dir.resolve(name))) {
            throw new IllegalArgumentException(name + " is not in " + dir);
        }
        Map<String, Object> o = new LinkedHashMap<>();
        o.put("os", system[0]);
        o.put("arch", system[1]);
        o.put("file", name);
        return o;
    }

    /** The serial after the release {@code previous}'s manifest, which must read as one. */
    static long after(Path previous) throws IOException {
        return Release.parse(Json.object(Files.readString(previous, StandardCharsets.UTF_8))).serial() + 1;
    }

    /** {@code spec} published into {@code downloads} as release {@code serial} (1 or more), signed with {@code keyFile}. */
    static void publish(Path keyFile, Path spec, Path downloads, long serial) throws IOException, GeneralSecurityException {
        if (serial < 1) {
            throw new IllegalArgumentException("a release's serial is 1 or more: " + serial);
        }
        Map<String, Object> s = Json.object(Files.readString(spec, StandardCharsets.UTF_8));
        Path base = spec.toAbsolutePath().getParent();
        Path objects = Files.createDirectories(downloads);
        Map<String, String> names = new java.util.HashMap<>();
        Path live = downloads.resolve(Release.FILE);
        Map<String, Object> m = new LinkedHashMap<>();
        m.put("format", 1L);
        m.put("serial", serial);
        m.put("tag", Json.string(s, "tag"));
        if (s.get("launcher") != null) {
            Map<String, Object> l = Json.map(s, "launcher");
            Map<String, Object> out = new LinkedHashMap<>();
            out.put("version", Json.string(l, "version"));
            out.putAll(object(l, base, objects, names));
            out.put("runtime", l.get("runtime"));
            List<Object> natives = new ArrayList<>();
            for (Map<String, Object> n : Json.maps(l, "natives")) {
                natives.add(object(n, base, objects, names));
            }
            if (!natives.isEmpty()) {
                out.put("natives", natives);
            }
            List<Object> packages = new ArrayList<>();
            for (Map<String, Object> p : Json.maps(l, "packages")) {
                Map<String, Object> o = new LinkedHashMap<>();
                o.put("kind", Json.string(p, "kind"));
                o.putAll(object(p, base, objects, names));
                packages.add(o);
            }
            if (!packages.isEmpty()) {
                out.put("packages", packages);
            }
            m.put("launcher", out);
        }
        List<Object> runtimes = new ArrayList<>();
        for (Map<String, Object> r : Json.maps(s, "runtimes")) {
            Map<String, Object> out = new LinkedHashMap<>();
            out.put("id", Json.string(r, "id"));
            out.putAll(object(r, base, objects, names));
            out.put("java", Json.string(r, "java"));
            runtimes.add(out);
        }
        m.put("runtimes", runtimes);
        List<Object> clients = new ArrayList<>();
        for (Map<String, Object> c : Json.maps(s, "clients")) {
            Map<String, Object> out = new LinkedHashMap<>();
            for (String k : List.of("id", "name", "version")) {
                out.put(k, Json.string(c, k));
            }
            out.put("runtime", c.get("runtime"));
            out.put("main", Json.string(c, "main"));
            out.put("realms", Json.strings(c, "realms"));
            if (c.get("workdir") != null) {
                out.put("workdir", Json.string(c, "workdir"));
            }
            if (c.get("folder") != null) {
                out.put("folder", Json.string(c, "folder"));
            }
            if (Boolean.TRUE.equals(c.get("byHand"))) {
                out.put("byHand", true);
            }
            if (c.get("examples") != null) {
                out.put("examples", Json.string(c, "examples"));
            }
            if (c.get("scripts") != null) {
                out.put("scripts", Json.string(c, "scripts"));
            }
            if (c.get("accounts") != null) {
                out.put("accounts", Json.string(c, "accounts"));
            }
            List<Object> artifacts = new ArrayList<>();
            for (Map<String, Object> a : Json.maps(c, "artifacts")) {
                artifacts.add(object(a, base, objects, names));
            }
            out.put("artifacts", artifacts);
            clients.add(out);
        }
        m.put("clients", clients);
        byte[] manifest = (Json.write(m) + "\n").getBytes(StandardCharsets.UTF_8);
        Release.parse(Json.object(new String(manifest, StandardCharsets.UTF_8)));
        byte[] sig = sign(keyFile, manifest);
        String sigText = signatureFile(publicKey(keyFile), sig);
        Path tmpManifest = Files.createTempFile(downloads, ".release", ".tmp");
        Path tmpSig = Files.createTempFile(downloads, ".release", ".tmp");
        Files.write(tmpManifest, manifest);
        Files.writeString(tmpSig, sigText, StandardCharsets.US_ASCII);
        Files.move(tmpManifest, live, StandardCopyOption.REPLACE_EXISTING);
        Files.move(tmpSig, downloads.resolve(Release.SIGNATURE), StandardCopyOption.REPLACE_EXISTING);
    }

    /**
     * An artifact of the spec copied into {@code dir} under its own name (its asset's), which no other file of the release
     * may hold ({@code names}: each name taken so far, by its SHA-256): its os, arch, asset, sha256 and size.
     */
    private static Map<String, Object> object(Map<String, Object> a, Path base, Path dir, Map<String, String> names)
            throws IOException {
        Path file = base.resolve(Json.string(a, "file"));
        byte[] bytes = Files.readAllBytes(file);
        String sha = HexFormat.of().formatHex(Release.sha256(bytes));
        String name = file.getFileName().toString();
        if (!sha.equals(names.getOrDefault(name, sha))) {
            throw new IllegalArgumentException(name + ": two files of the release have that name");
        }
        names.put(name, sha);
        Path to = dir.resolve(name);
        if (!Files.exists(to) || !Files.isSameFile(file, to)) {
            Path tmp = Files.createTempFile(dir, ".object", ".tmp");
            Files.write(tmp, bytes);
            Files.move(tmp, to, StandardCopyOption.REPLACE_EXISTING);
        }
        Map<String, Object> out = new LinkedHashMap<>();
        out.put("os", Json.stringOr(a, "os", "any"));
        out.put("arch", Json.stringOr(a, "arch", "any"));
        out.put("asset", name);
        out.put("sha256", sha);
        out.put("size", (long) bytes.length);
        return out;
    }
}
