package fastrsc.content.api.model.entity.update;

import fastrsc.content.api.model.entity.Mob;
import fastrsc.content.api.model.entity.player.Player;

/** Upstream's {@code ChatMessage} (model/entity/update/ChatMessage.java): a line, who said it and to whom. */
public class ChatMessage {

    private final Mob sender;
    private final String messageString;
    private final Mob recipient;
    private final boolean muted;
    /** In the form a staff member's {@code ::say} as a player makes: typed, so the public map never shows it. */
    private final boolean typed;

    /** ChatMessage.java:28-34: a plugin's line, said to the other side. */
    public ChatMessage(Mob sender, String message, Mob recipient) {
        this.sender = sender;
        this.messageString = message;
        this.recipient = recipient;
        this.muted = false;
        this.typed = false;
    }

    /** ChatMessage.java:36-41: public chat. */
    public ChatMessage(Player sender2, String readString) {
        this.sender = sender2;
        this.messageString = readString;
        this.recipient = null;
        this.muted = false;
        this.typed = true;
    }

    public Mob getSender() {
        return sender;
    }

    public Mob getRecipient() {
        return recipient;
    }

    public String getMessageString() {
        return messageString;
    }

    public boolean getMuted() {
        return muted;
    }

    public boolean typed() {
        return typed;
    }
}
