package fastrsc.sandbox.compiler;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.UncheckedIOException;
import java.nio.charset.StandardCharsets;
import org.teavm.dependency.AbstractDependencyListener;
import org.teavm.dependency.DependencyAgent;
import org.teavm.vm.spi.TeaVMHost;
import org.teavm.vm.spi.TeaVMPlugin;

/**
 * Links the content's plugin classes, which the registry makes by name (Registry.instantiate) and no code names, so the
 * module holds them and {@link Reflection} lets {@code Class.forName} find them. The list is the build's
 * ({@code pluginList}), one class a line, on the world's class path alone.
 */
public final class Plugins implements TeaVMPlugin {

    static final String LIST = "fastrsc/sandbox/compiler/plugins.txt";

    @Override
    public void install(TeaVMHost host) {
        host.add(new AbstractDependencyListener() {
            @Override
            public void started(DependencyAgent agent) {
                try (InputStream in = agent.getClassLoader().getResourceAsStream(LIST)) {
                    if (in == null) {
                        // A program but the world's (the class library's conformance program): no plugins.
                        return;
                    }
                    BufferedReader r = new BufferedReader(new InputStreamReader(in, StandardCharsets.UTF_8));
                    for (String name = r.readLine(); name != null; name = r.readLine()) {
                        if (!name.isBlank()) {
                            agent.linkClass(name.strip());
                        }
                    }
                } catch (IOException e) {
                    throw new UncheckedIOException(e);
                }
            }
        });
    }
}
