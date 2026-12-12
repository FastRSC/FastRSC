package fastrsc.sandbox.compiler;

import org.teavm.extension.spi.reflection.SimpleReflectionPolicy;

/**
 * What the world reflects on: the configuration's public fields (ServerConfiguration), and the plugin classes the
 * registry makes by name (Registry).
 */
public class Reflection extends SimpleReflectionPolicy {
    @Override
    protected void setup() {
        selectClass("fastrsc.content.api.ServerConfiguration").reflectablePublicFields();
        selectPackage("fastrsc.content.plugins", true).foundByName().reflectableMethods(named("<init>"));
    }
}
