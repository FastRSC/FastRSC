package orsc.teavm;

import org.teavm.extension.Autoregistered;
import org.teavm.extension.spi.substitution.SimpleSubstitutionPolicy;
import org.teavm.extension.spi.substitution.SubstitutionSink;

/**
 * Lets this client supply JDK classes in place of the ones Client_Base names, the way TeaVM supplies the rest:
 * {@code java.x.Y} is replaced by {@code orsc.teavm.classlib.java.x.TY} wherever that class exists and TeaVM has none of
 * its own (TeaVM's are found first). So Client_Base keeps {@link java.net.Socket}, a WebSocket here, unchanged.
 *
 * <p>Runs inside the TeaVM compiler only; it is never part of the generated JavaScript.
 */
@Autoregistered
public class ClassLibrarySubstitution extends SimpleSubstitutionPolicy {
	@Override
	public void contribute(SubstitutionSink sink) {
		sink.selectClasses(inPackage("java", true))
			.packagePrefix("orsc.teavm.classlib.")
			.simpleNamePrefix("T");
	}
}
