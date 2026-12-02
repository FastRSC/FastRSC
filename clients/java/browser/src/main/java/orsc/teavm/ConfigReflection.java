package orsc.teavm;

import org.teavm.extension.Autoregistered;
import org.teavm.extension.spi.reflection.SimpleReflectionPolicy;

/**
 * {@link orsc.Config} saves and applies its settings by reflection, a field named after each setting. TeaVM keeps
 * reflection metadata only for the members a policy names, so this names the fields of Config.
 *
 * <p>Runs inside the TeaVM compiler only; it is never part of the generated JavaScript.
 */
@Autoregistered
public class ConfigReflection extends SimpleReflectionPolicy {
	@Override
	protected void setup() {
		selectClass("orsc.Config").reflectableFields(field -> true);
	}
}
