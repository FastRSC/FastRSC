package fastrsc.harness.replay;

import java.sql.Driver;
import java.sql.DriverManager;
import java.sql.SQLException;
import java.util.Collections;

/**
 * Deregisters the JDBC drivers a target jar registered, which {@link DriverManager} would otherwise
 * hold, and through them the jar's loader. {@link TargetServer} defines this class in a child of that
 * loader: DriverManager lists and deregisters a driver only for code that can see the driver's class.
 */
public final class DriverRelease implements Runnable {

    @Override
    public void run() {
        ClassLoader jar = DriverRelease.class.getClassLoader().getParent();
        for (Driver d : Collections.list(DriverManager.getDrivers())) {
            if (d.getClass().getClassLoader() == jar) {
                try {
                    DriverManager.deregisterDriver(d);
                } catch (SQLException e) {
                    throw new IllegalStateException("could not deregister " + d.getClass().getName(), e);
                }
            }
        }
    }
}
