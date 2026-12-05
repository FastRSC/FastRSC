package fastrsc.world.defs;

import java.util.List;

/** {@code external/CerterDef.java}. Loaded from {@code defs/extras/NpcCerters.xml}; components are named after upstream's fields. */
public record CerterDef(
        List<CertDef> certs,
        String type) {}
