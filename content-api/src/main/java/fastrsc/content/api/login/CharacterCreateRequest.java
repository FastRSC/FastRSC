package fastrsc.content.api.login;

import fastrsc.content.api.Server;
import fastrsc.server.Unreachable;

/**
 * Upstream's {@code CharacterCreateRequest} (com/openrsc/server/login/CharacterCreateRequest.java), kept for the
 * signature of {@code ::simregister} (SuperModerator.java:752-762), which this server does not support. The engine's
 * registration is {@code fastrsc.server.login.Logins}.
 */
public class CharacterCreateRequest extends LoginExecutorProcess {

    public CharacterCreateRequest(Server server, String username, String ip, int clientVersion) {
        throw new Unreachable("::simregister, the only caller, is refused before its plugin runs (UnsupportedCommands)");
    }

    public byte validateRegister() {
        throw new Unreachable("no CharacterCreateRequest is ever made");
    }
}
