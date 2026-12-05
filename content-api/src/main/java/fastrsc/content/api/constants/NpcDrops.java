package fastrsc.content.api.constants;

import fastrsc.content.api.content.DropTable;

/** Upstream's {@code NpcDrops} (com/openrsc/server/constants/NpcDrops.java), kept for the signature of {@code ::droptest}, which this server does not support. */
public class NpcDrops {


    public DropTable getDropTable(int npcId) {
        throw new fastrsc.server.Unreachable("::droptest, the only caller, is refused before its plugin runs (UnsupportedCommands)");
    }
}
