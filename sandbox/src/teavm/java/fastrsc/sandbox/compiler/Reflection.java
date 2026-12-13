package fastrsc.sandbox.compiler;

import org.teavm.extension.spi.reflection.SimpleReflectionPolicy;

/**
 * What the world reflects on: the configuration's public fields (ServerConfiguration).
 */
public class Reflection extends SimpleReflectionPolicy {
    @Override
    protected void setup() {
        selectClass("fastrsc.content.api.ServerConfiguration").reflectablePublicFields();
    }
}
