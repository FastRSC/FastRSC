package fastrsc.server.model.player;

/** An open option menu's listener, upstream's {@code MenuOptionListener} as the reply handler calls it. */
public interface MenuHandler {

    /** The options shown, as the digest lists them. */
    String[] getOptions();

    /** The option's text, or null off the list (MenuOptionListener.java:22-27). */
    String getOption(int index);

    /** The reply: {@code reply} is the option's text, "" for option 30, null for -1 (MenuReplyHandler.java:19-28). */
    void handleReply(int option, String reply);
}
