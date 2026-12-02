package fastrsc.content.api.external;

/** Upstream's {@code CerterDef} (com/openrsc/server/external/CerterDef.java): a certer's certificates, the engine's. */
public class CerterDef {

    private final fastrsc.world.defs.CerterDef def;

    public CerterDef(fastrsc.world.defs.CerterDef def) {
        this.def = def;
    }

    /** CerterDef.java:13-18: -1 off the list. */
    public int getCertID(int index) {
        if (index < 0 || index >= def.certs().size()) {
            return -1;
        }
        return def.certs().get(index).certID();
    }

    /** CerterDef.java:20-26. */
    public String[] getCertNames() {
        String[] names = new String[def.certs().size()];
        for (int i = 0; i < names.length; i++) {
            names[i] = def.certs().get(i).name();
        }
        return names;
    }

    /** CerterDef.java:28-34. */
    public String[] getFromCertOpts() {
        String[] opts = new String[def.certs().size()];
        for (int i = 0; i < opts.length; i++) {
            opts[i] = def.certs().get(i).fromCertOpt();
        }
        return opts;
    }

    /** CerterDef.java:36-42. */
    public String[] getToCertOpts() {
        String[] opts = new String[def.certs().size()];
        for (int i = 0; i < opts.length; i++) {
            opts[i] = def.certs().get(i).toCertOpt();
        }
        return opts;
    }

    /** CerterDef.java:44-49: -1 off the list. */
    public int getItemID(int index) {
        if (index < 0 || index >= def.certs().size()) {
            return -1;
        }
        return def.certs().get(index).itemID();
    }

    /** CerterDef.java:51-53. */
    public String getType() {
        return def.type();
    }
}
