package openrsc.bot.api.packets;

import openrsc.bot.api.Packet;

/**
 * The ironman interface's option {@code action}: 0 asks for {@code mode} (0 none, 1 regular, 2 ultimate,
 * 3 hardcore), 1 for the setting {@code mode}; any other action carries nothing more. Ignored unless
 * {@code spawn_iron_man_npcs}; any mode may be taken on Tutorial Island.
 *
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/net/rsc/handlers/InterfaceOptionHandler.java#L135-L245">InterfaceOptionHandler.handleIronmanMode</a>
 * @see <a href="https://gitlab.com/openrsc/openrsc/-/blob/273e630b6/server/src/com/openrsc/server/net/rsc/parsers/impl/PayloadCustomParser.java#L894-L899">PayloadCustomParser, the ironman option</a>
 */
public record IronmanModePacket(int action, int mode) implements Packet {}
