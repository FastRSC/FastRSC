package fastrsc.server;

import java.lang.annotation.Documented;
import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;

/**
 * The method's result says whether it did what it was asked (an item added, removed, moved; a write or a countdown
 * started): a caller reads it. Where the call cannot fail, or upstream drops the same result, the caller says so with
 * {@code var _ = ...}. An override's result means the same. {@code CheckResultTest} fails on any call that drops it.
 */
@Documented
@Retention(RetentionPolicy.CLASS)
@Target(ElementType.METHOD)
public @interface CheckResult {}
