package fastrsc.world.defs;

/** {@code external/CertDef.java}: one certificate a certer trades. Loaded from {@code defs/extras/NpcCerters.xml}; components are named after upstream's fields. */
public record CertDef(
        int certID,
        int itemID,
        String name,
        String fromCertOpt,
        String toCertOpt) {}
