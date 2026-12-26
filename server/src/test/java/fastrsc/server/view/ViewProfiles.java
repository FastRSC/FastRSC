package fastrsc.server.view;

import fastrsc.server.protocol.ClientProfile;
import java.lang.reflect.RecordComponent;

/** Client profiles for tests of the view's passes. */
final class ViewProfiles {

    private ViewProfiles() {}

    /** {@code p} with no cap on the ground items a viewer is shown, for tests of what the passes send of every item in view. */
    static ClientProfile everyGroundItem(ClientProfile p) {
        try {
            RecordComponent[] parts = ClientProfile.class.getRecordComponents();
            Object[] values = new Object[parts.length];
            Class<?>[] types = new Class<?>[parts.length];
            for (int i = 0; i < parts.length; i++) {
                types[i] = parts[i].getType();
                values[i] = parts[i].getName().equals("maxGroundItems") ? Integer.MAX_VALUE : parts[i].getAccessor().invoke(p);
            }
            return ClientProfile.class.getDeclaredConstructor(types).newInstance(values);
        } catch (ReflectiveOperationException e) {
            throw new AssertionError(e);
        }
    }
}
