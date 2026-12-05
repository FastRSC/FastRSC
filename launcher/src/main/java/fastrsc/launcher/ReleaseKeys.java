package fastrsc.launcher;

import java.util.Base64;
import java.util.List;

/**
 * The keys a release must be signed by (docs/launcher.md §6.3): raw Ed25519 public keys. A new key is added in one
 * launcher release and the old one dropped in a later one, so every installed launcher follows the change.
 */
final class ReleaseKeys {

    /** The release key; its private half is the workstation's alone. */
    static final List<byte[]> TRUSTED = List.of(Base64.getDecoder().decode("sdVf2pYy625FOBhJ6JymF6AX3WLhbxSWIKo5farqd2M="));

    private ReleaseKeys() {}
}
