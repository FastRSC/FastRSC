package fastrsc.sandbox.compiler;

import org.teavm.extension.spi.substitution.SimpleSubstitutionPolicy;
import org.teavm.extension.spi.substitution.SubstitutionSink;

/** The libraries the world calls that TeaVM cannot compile, read as this module's ({@code fastrsc.sandbox.lib}). */
public class Libraries extends SimpleSubstitutionPolicy {
    @Override
    public void contribute(SubstitutionSink sink) {
        sink.selectClasses(inPackage("org.apache.logging.log4j")).packagePrefix("fastrsc.sandbox.lib.");
    }
}
