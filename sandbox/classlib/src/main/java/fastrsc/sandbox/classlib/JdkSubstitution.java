package fastrsc.sandbox.classlib;

import org.teavm.extension.spi.substitution.SimpleSubstitutionPolicy;
import org.teavm.extension.spi.substitution.SubstitutionSink;

/**
 * The JDK packages outside {@code java.*} the world calls, read as this class library's, named as TeaVM names its own
 * ({@code org.w3c.dom.Node} is {@code org.teavm.classlib.org.w3c.dom.TNode}).
 */
public class JdkSubstitution extends SimpleSubstitutionPolicy {
    @Override
    public void contribute(SubstitutionSink sink) {
        sink.selectClasses(inPackage("jdk.jfr").or(inPackage("jdk.internal.vm")).or(inPackage("com.sun.management"))
                        .or(inPackage("org.w3c.dom")).or(inPackage("org.xml.sax")).or(inPackage("javax.xml.parsers"))
                        .or(inPackage("javax.crypto", true)).or(inPackage("javax.net.ssl")).or(inPackage("javax.management", true)))
                .packagePrefix("org.teavm.classlib.")
                .simpleNamePrefix("T");
    }
}
