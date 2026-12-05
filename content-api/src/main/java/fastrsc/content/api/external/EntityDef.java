package fastrsc.content.api.external;

/** Upstream's {@code EntityDef} (external/EntityDef.java). */
public abstract class EntityDef {

    public String description;
    public String name;

    /** A definition no view fills yet. */
    protected EntityDef() {}

    protected EntityDef(String name, String description) {
        this.name = name;
        this.description = description;
    }

    public String getDescription() {
        return description;
    }

    public String getName() {
        return name;
    }
}
