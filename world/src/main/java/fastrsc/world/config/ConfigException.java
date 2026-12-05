package fastrsc.world.config;

/** A setting upstream would stop the server over, with upstream's message, or one this server refuses to boot with. */
public final class ConfigException extends RuntimeException {
    private static final long serialVersionUID = 1L;

    public ConfigException(String message) {
        super(message);
    }

    public ConfigException(String message, Throwable cause) {
        super(message, cause);
    }
}
