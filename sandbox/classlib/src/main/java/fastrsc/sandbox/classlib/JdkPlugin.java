package fastrsc.sandbox.classlib;

import org.teavm.classlib.impl.JCLPlugin;
import org.teavm.model.MethodReference;
import org.teavm.model.ValueType;
import org.teavm.vm.spi.After;
import org.teavm.vm.spi.TeaVMHost;
import org.teavm.vm.spi.TeaVMPlugin;

/**
 * Records' equals, hashCode and toString as the JDK makes them ({@link JdkRecordMethods}), in place of TeaVM's: installed
 * after TeaVM's class library plugin, whose substitutor for the same bootstrap this replaces (JCLPlugin.java:119-125).
 */
@After(JCLPlugin.class)
public final class JdkPlugin implements TeaVMPlugin {

    @Override
    public void install(TeaVMHost host) {
        host.add(new MethodReference("java.lang.runtime.ObjectMethods", "bootstrap",
                ValueType.object("java.lang.invoke.MethodHandles$Lookup"), ValueType.object("java.lang.String"),
                ValueType.object("java.lang.invoke.TypeDescriptor"), ValueType.object("java.lang.Class"),
                ValueType.object("java.lang.String"),
                ValueType.arrayOf(ValueType.object("java.lang.invoke.MethodHandle")),
                ValueType.object("java.lang.Object")), new JdkRecordMethods());
    }
}
