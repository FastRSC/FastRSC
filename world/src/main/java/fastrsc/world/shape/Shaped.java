package fastrsc.world.shape;

import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;

/**
 * On a package: its records' {@link RecordShape}s are generated into the package's {@code Shapes}, whose
 * {@code of(Class)} answers for each record of the package not private, nested ones too.
 */
@Retention(RetentionPolicy.SOURCE)
@Target(ElementType.PACKAGE)
public @interface Shaped {}
