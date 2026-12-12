package fastrsc.sandbox.compiler;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import java.util.Collection;
import org.teavm.extension.spi.resources.ResourcesPolicy;

/** The world's class path data (its spawn, drop and quest tables): every resource its modules hold, as the build lists them. */
public class Resources implements ResourcesPolicy {
    static final String LIST = "fastrsc/sandbox/compiler/resources.txt";

    @Override
    public String[] supplyResources(Collection<? extends String> classNames) {
        try (InputStream in = Resources.class.getClassLoader().getResourceAsStream(LIST)) {
            if (in == null) {
                throw new IllegalStateException("no " + LIST + " on the class path");
            }
            return new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8)).lines()
                    .filter(l -> !l.isBlank()).toArray(String[]::new);
        } catch (IOException e) {
            throw new UncheckedIOException(e);
        }
    }
}
