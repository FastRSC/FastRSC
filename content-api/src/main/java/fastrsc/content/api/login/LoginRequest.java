package fastrsc.content.api.login;

import fastrsc.content.api.Server;
import fastrsc.content.api.model.entity.player.Player;
import fastrsc.server.Unreachable;

/**
 * Upstream's {@code LoginRequest} (com/openrsc/server/login/LoginRequest.java), kept for the signature of
 * {@code ::simlogin} (SuperModerator.java:728-750), which this server does not support. The engine's logins are
 * {@code fastrsc.server.login.Logins}.
 */
public abstract class LoginRequest extends LoginExecutorProcess {

    protected LoginRequest(Server server, String username, String ip, int clientVersion) {
        throw new Unreachable("::simlogin, the only caller, is refused before its plugin runs (UnsupportedCommands)");
    }

    public abstract void loginValidated(int response);

    public abstract void loadingComplete(Player loadedPlayer);

    public ValidatedLogin validateLogin() {
        throw new Unreachable("no LoginRequest is ever made");
    }
}
