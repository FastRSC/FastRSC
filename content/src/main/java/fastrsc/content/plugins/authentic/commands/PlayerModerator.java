package fastrsc.content.plugins.authentic.commands;

import fastrsc.content.api.constants.AppearanceId;
import fastrsc.content.api.constants.NpcId;
import fastrsc.content.api.database.GameDatabaseException;
import fastrsc.content.api.database.impl.mysql.queries.logging.StaffLog;
import fastrsc.content.api.database.struct.LinkedPlayer;
import fastrsc.content.api.database.struct.PlayerIps;
import fastrsc.content.api.event.rsc.ImmediateEvent;
import fastrsc.content.api.external.NPCDef;
import fastrsc.content.api.model.entity.GameObject;
import fastrsc.content.api.model.entity.npc.Npc;
import fastrsc.content.api.model.entity.player.Player;
import java.util.stream.Collectors;
import fastrsc.content.api.net.rsc.ActionSender;
import fastrsc.content.api.plugins.triggers.CommandTrigger;
import fastrsc.content.api.util.rng.Rng;
import fastrsc.content.api.util.rng.Scope;
import fastrsc.content.api.util.rng.Streams;
import fastrsc.content.api.util.rsc.AppearanceRetroConverter;
import fastrsc.content.api.util.rsc.DataConversions;
import fastrsc.content.api.util.rsc.MessageType;
import fastrsc.content.api.util.rsc.StringUtil;
import org.apache.logging.log4j.LogManager;
import org.apache.logging.log4j.Logger;

import java.util.*;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.stream.Collectors;

import static fastrsc.content.api.constants.AppearanceId.*;
import static fastrsc.content.api.plugins.Functions.*;
import fastrsc.content.runtime.Script;

public final class PlayerModerator implements CommandTrigger {
	private static final Logger LOGGER = LogManager.getLogger(PlayerModerator.class);

	public static String messagePrefix = null;
	public static String badSyntaxPrefix = null;

	public static final int REGULAR_MUTE = 0;
	public static final int GLOBAL_MUTE = 1;

	public boolean blockCommand(Player player, String command, String[] args) {
		// A sanction command asks the staff rules' capability, the website's, in place of the plugin's test: a deliberate deviation (design §2, D-staff-rules-in-game).
		return fastrsc.content.api.util.StaffRank.reaches(player, "PlayerModerator", command, args, player.isMod() || player.isPlayerMod());
	}

	@Override
	public void onCommand(Script script, Player player, String command, String[] args) {
		if(messagePrefix == null) {
			messagePrefix = config(script).MESSAGE_PREFIX;
		}
		if(badSyntaxPrefix == null) {
			badSyntaxPrefix = config(script).BAD_SYNTAX_PREFIX;
		}

		if (command.equalsIgnoreCase("gmute")) {
			mutePlayerGlobal(player, command, args);
		} else if (command.equalsIgnoreCase("ungmute")) {
			unmutePlayerGlobal(player, command, args);
		} else if (command.equalsIgnoreCase("mute")) {
			mutePlayer(player, command, args);
		} else if (command.equalsIgnoreCase("unmute")) {
			unmutePlayer(player, command, args);
		} else if (command.equalsIgnoreCase("muteall")) {
			mutePlayersByRelatedIps(player, command, args);
		} else if (command.equalsIgnoreCase("unmuteall")) {
			unmutePlayersByRelatedIps(player, command, args);
		} else if (command.equalsIgnoreCase("alert")) {
			showPlayerAlertBox(player, command, args);
		} else if (command.equalsIgnoreCase("set_icon")) {
			setIcon(player, args);
		} else if (command.equalsIgnoreCase("redhat") || command.equalsIgnoreCase("rhel")) {
			setRedHat(player);
		} else if (command.equalsIgnoreCase("robe") || command.equalsIgnoreCase("setrobe") || command.equalsIgnoreCase("setrobes")) {
			setRobes(script, player, args);
		} else if (command.equalsIgnoreCase("becomeNpc") || command.equalsIgnoreCase("morph") || command.equalsIgnoreCase("morphNpc")) {
			becomeNpc(script, player, args);
		} else if (command.equalsIgnoreCase("becomegod")) {
			becomeGod(script, player);
		} else if (command.equalsIgnoreCase("speaktongues")) {
			speakTongues(script, player, 2);
		} else if (command.equalsIgnoreCase("restorehumanity") || command.equalsIgnoreCase("resetappearance")) {
			restoreHumanity(script, player, args);
		} else if (command.equalsIgnoreCase("become")) {
			if (args[0].equalsIgnoreCase("god")) {
				becomeGod(script, player);
			} else if (args[0].equalsIgnoreCase("lain")) {
				if (player.isEvent()) {
					player.becomeLain(true, 5);
				}
			} else {
				becomeNpc(script, player, args);
			}
		} else if (command.equalsIgnoreCase("check")) {
			queryPlayerAlternateCharacters(player, command, args);
		} else if (command.equalsIgnoreCase("uptime")) {
			uptime(player);
		}
	}

	private String stripPort(String ip) {
		// Sometimes we have slashes in IPs that need to be removed
		ip = ip.replaceAll("/","");

		// IPv4
		if (ip.contains(".") && ip.contains(":")) {
			return ip.substring(0, ip.lastIndexOf(":"));
		}
		return ip;
	}

	private void queryPlayerAlternateCharacters(Player player, String command, String[] args) {
		if(args.length < 1) {
			player.message(badSyntaxPrefix + command.toUpperCase() + " [player]");
			return;
		}

		String targetUsername = args[0].replace('.', ' ');
		Player target = player.getWorld().getPlayer(DataConversions.usernameToHash(targetUsername));


		player.getWorld().getServer().submitSql(() -> {
			try {
				PlayerIps playerIps = player.getWorld().getServer().getDatabase().playerIps(targetUsername);

				if(playerIps == null) {
					player.getWorld().getServer().getGameEventHandler().add(new ImmediateEvent(player.getWorld(), "queryPlayerAlternateCharacters Player Message 1") {
						@Override
						public void action() {
							player.message(messagePrefix + "No character named '" + targetUsername + "' is online or was found in the database.");
						}
					});
					return;
				}

				// Here we are going to get rid of localhost IP (127.0.0.1) because historically all webclient player shared that IP.
				// We also want to get rid of 0.0.0.0 from the login IP, since that just means that the player has never logged in.
				// First we need to get rid of the ports though
				playerIps.creationIp = stripPort(playerIps.creationIp);
				playerIps.loginIp = stripPort(playerIps.loginIp);

				boolean localCreationIp = playerIps.creationIp.equals("127.0.0.1");
				boolean localLoginIp = playerIps.loginIp.equals("127.0.0.1");
				boolean neverLoggedIn = playerIps.loginIp.equals("0.0.0.0");

				if ((localCreationIp && localLoginIp) || (localCreationIp && neverLoggedIn)) {
					player.getWorld().getServer().getGameEventHandler().add(new ImmediateEvent(player.getWorld(), "queryPlayerAlternateCharacters Player Message 2") {
						@Override
						public void action() {
							player.message(messagePrefix + targetUsername + " was a webclient-only player");
						}
					});
					return;
				} else if (localCreationIp) {
					playerIps.creationIp = playerIps.loginIp;
				} else if (localLoginIp || neverLoggedIn) {
					playerIps.loginIp = playerIps.creationIp;
				}

				final List<LinkedPlayer> linkedPlayers;
				try {
					linkedPlayers = new ArrayList<LinkedPlayer>(Arrays.asList(
						player.getWorld().getServer().getDatabase().linkedPlayers(playerIps.loginIp, playerIps.creationIp)
					));
				} catch (final GameDatabaseException ex) {
					player.getWorld().getServer().getGameEventHandler().add(new ImmediateEvent(player.getWorld(), "queryPlayerAlternateCharacters Player Message 3") {
						@Override
						public void action() {
							player.message(messagePrefix + "A MySQL error has occured! " + ex.getMessage());
						}
					});
					LOGGER.catching(ex);
					return;
				}

				boolean noBox = !player.getClientLimitations().supportsMessageBox;

				StringBuilder builder = new StringBuilder(target == null ? "@red@" : "@gre@")
					.append(targetUsername.toUpperCase());

				if (target != null) {
					builder.append(" (" + target.getX() + "," + target.getY() + ")");
				}
				builder.append(" @whi@currently has ")
					.append(linkedPlayers.size() > 0 ? "@gre@" : "@red@")
					.append(linkedPlayers.size())
					.append(" @whi@registered characters.");
				final String characters =  builder.toString();
				if (noBox) {
					player.getWorld().getServer().getGameEventHandler().add(new ImmediateEvent(player.getWorld(), "queryPlayerAlternateCharacters Player Message 4") {
						@Override
						public void action() {
							player.playerServerMessage(MessageType.QUEST, characters);
						}
					});
					builder.setLength(0);
				}

				// The staff rules' IP rank, a deliberate deviation (design §2, D-staff-ips): upstream's is the administrator.
				if(fastrsc.content.api.util.StaffRank.seesIps(player)) {
					if (noBox) {
						player.getWorld().getServer().getGameEventHandler().add(new ImmediateEvent(player.getWorld(), "queryPlayerAlternateCharacters Player Message 5") {
							@Override
							public void action() {
								player.playerServerMessage(MessageType.QUEST, "IP Address: " + playerIps.loginIp);
							}
						});
					} else {
						builder.append(" %Last Login IP Address: ")
							.append(playerIps.loginIp);
					}
				}

				if (linkedPlayers.size() > 0) {
					if (!noBox) {
						builder.append(" % % They are: ");
					}
				}

				for (int i = 0; i < linkedPlayers.size(); i++) {
					builder.append("@yel@")
						.append(player.getWorld().getPlayer(DataConversions.usernameToHash(linkedPlayers.get(i).username)) != null
							? "@gre@" : "@red@")
						.append(linkedPlayers.get(i).username);

					// Determine if the player is banned
					long banned = linkedPlayers.get(i).banned;
					if (banned == -1) {
						builder.append(" (B -1)");
					} else if (banned > 0) {
						long bannedFor = banned - player.getWorld().wallTime();
						if (bannedFor > 0) {
							builder.append(" (B ")
								.append(bannedFor / 60000)
								.append(")");
						}
					} else {
						// Determine if the player is muted, but we don't care if they're already banned
						long regularMuted = linkedPlayers.get(i).mute_expires;

						if (regularMuted == -1) {
							builder.append(" (M -1)");
						} else if (regularMuted > 0) {
							long mutedFor = regularMuted - player.getWorld().wallTime();
							if (mutedFor > 0) {
								builder.append(" (M ")
									.append(mutedFor / 60000)
									.append(")");
							}
						} else {
							// Check for a global mute. Again, we don't care about this if they're already banned or muted
							long globalMuted = linkedPlayers.get(i).global_mute;
							if (globalMuted == -1) {
								builder.append(" (GM -1)");
							} else if (globalMuted > 0) {
								long mutedFor = globalMuted - player.getWorld().wallTime();
								if (mutedFor > 0) {
									builder.append(" (GM ")
										.append(mutedFor / 60000)
										.append(")");
								}
							}
						}
					}

					if (i != linkedPlayers.size() - 1) {
						builder.append("@whi@, ");
					}
					final String character = builder.toString();
					if (noBox) {
						player.getWorld().getServer().getGameEventHandler().add(new ImmediateEvent(player.getWorld(), "queryPlayerAlternateCharacters Player Message 6") {
							@Override
							public void action() {
								player.playerServerMessage(MessageType.QUEST, character);
							}
						});
						builder.setLength(0);
					}
				}

				player.getWorld().getServer().getGameLogger().addQuery(new StaffLog(player, 18, target));
				if (!noBox) {
					player.getWorld().getServer().getGameEventHandler().add(new ImmediateEvent(player.getWorld(), "queryPlayerAlternateCharacters Player Message 7") {
						@Override
						public void action() {
							ActionSender.sendBox(player, builder.toString(), linkedPlayers.size() >= 8);
						}
					});
				}

			} catch (final GameDatabaseException ex) {
				LOGGER.catching(ex);
			}
		});
	}

	private void mute(final Player player, final Player targetPlayer, final int targetPlayerId,
					  final String targetPlayerUsername, final int duration, final boolean shadowMute,
					  final String reason, final int muteType) {
		final String muteText = muteType == REGULAR_MUTE ? " " : " global chat ";
		final String minuteText = duration == -1 ? "permanent" : duration + " minute";

		// A player online on another world takes the online path, the lines once the mute is made: a deliberate deviation (design §2, D-account-target-elsewhere).
		if (targetPlayer == null && fastrsc.content.api.util.Elsewhere.online(player, targetPlayerUsername)) {
			muteElsewhere(player, targetPlayerUsername, duration, shadowMute, reason, muteType, player.getGroupID());
			return;
		}

		// Player offline mute
		if (targetPlayer == null) {
			try {
				persistOfflineMute(player, targetPlayerId, duration, muteType);
				// A regular mute also covers global chat (mirrors Player.setMuteExpires, which writes both keys),
				// so keep the global mute value in sync for offline regular mutes and unmutes too. Without this an
				// offline regular unmute would leave a stale global_mute behind, and the force-check below (which
				// reads global_mute) would then wrongly report the player as still muted.
				if (muteType == REGULAR_MUTE) {
					persistOfflineMute(player, targetPlayerId, duration, GLOBAL_MUTE);
				}

			} catch (GameDatabaseException ex) {
				player.message(messagePrefix + "A database error has occurred while muting the player.");
				player.message("You will likely need to try again.");
				LOGGER.catching(ex);
				return;
			}
		} else { // The player is online
			if (duration == 0) {
				// Handle unmute
				if (!shadowMute) {
					targetPlayer.message("Your " + muteText + "mute has been lifted. Happy Classic Scaping!");
				}

				if (muteType == REGULAR_MUTE) {
					targetPlayer.setMuteExpires(player.getWorld().wallTime());
				} else {
					targetPlayer.setGlobalMuteExpires(player.getWorld().wallTime());
				}
			} else {
				// Handle muting
				if (!shadowMute) {
					targetPlayer.message(messagePrefix + "You have received a " + minuteText + muteText + "mute.");
				}

				final long endTime = duration == -1 ? -1 : player.getWorld().wallTime() + (duration * 60000L);
				if (muteType == REGULAR_MUTE) {
					targetPlayer.setMuteExpires(endTime);
				} else {
					targetPlayer.setGlobalMuteExpires(endTime);
				}
				targetPlayer.setShadowMute(shadowMute);
			}
		}
		// The mute is the user's, so the user's other characters online are told the online path's line too, the target's
		// offline or not: a deliberate deviation (design §2, D-user-state).
		if (!shadowMute) {
			fastrsc.content.api.util.Elsewhere.tellOtherCharacters(player, targetPlayerUsername, List.of(duration == 0
				? "Your " + muteText + "mute has been lifted. Happy Classic Scaping!"
				: messagePrefix + "You have received a " + minuteText + muteText + "mute."));
		}

		// Message the muter and log
		if (duration == 0) {
			// Unmute
			player.message(messagePrefix + "You have lifted the" + muteText + "mute of " + targetPlayerUsername + ".");

			player.getWorld().getServer().getGameLogger().addQuery(
				new StaffLog(player, 0, targetPlayer, targetPlayerUsername
					+ " had their " + muteText + "mute lifted."));
		} else {
			// Mute
			player.message(messagePrefix + "You have given " + targetPlayerUsername + " a " + minuteText + muteText + "mute.");

			player.getWorld().getServer().getGameLogger().addQuery(
				new StaffLog(player, 0, targetPlayer, targetPlayerUsername
					+ " was given a " + minuteText + muteText + "mute."
					+ (!reason.equals("") ? "Reason: " + reason : "")));
		}
	}

	/**
	 * {@link #mute} for a player online on another world (PlayerModerator.java:293-371): the mutes its online path sets
	 * (Player.java:1358-1369) made the user's in the store, which tests the target's rank on its stored group against
	 * {@code issuerGroup} (null for none, as for {@code ::muteall}'s linked accounts), and the target told on its own world; the staff member's lines and the staff row once the mute is made. A deliberate deviation (design §2, D-account-target-elsewhere).
	 */
	private void muteElsewhere(final Player player, final String targetPlayerUsername, final int duration, final boolean shadowMute,
							   final String reason, final int muteType, final Integer issuerGroup) {
		final String muteText = muteType == REGULAR_MUTE ? " " : " global chat ";
		final String minuteText = duration == -1 ? "permanent" : duration + " minute";
		final long now = player.getWorld().wallTime();
		final long end = duration == 0 ? now : duration == -1 ? -1 : now + (duration * 60000L);
		List<fastrsc.server.persist.CharacterStore.FlagChange> keys = new ArrayList<>();
		if (muteType == REGULAR_MUTE) {
			keys.add(new fastrsc.server.persist.CharacterStore.FlagChange(fastrsc.server.persist.CharacterStore.Flag.MUTE_EXPIRES, end, fastrsc.server.persist.CharacterStore.FlagMode.SET));
		}
		keys.add(new fastrsc.server.persist.CharacterStore.FlagChange(fastrsc.server.persist.CharacterStore.Flag.GLOBAL_MUTE, end, fastrsc.server.persist.CharacterStore.FlagMode.SET));
		List<String> lines = new ArrayList<>();
		if (duration == 0) {
			if (!shadowMute) {
				lines.add("Your " + muteText + "mute has been lifted. Happy Classic Scaping!");
			}
		} else {
			if (!shadowMute) {
				lines.add(messagePrefix + "You have received a " + minuteText + muteText + "mute.");
			}
			keys.add(new fastrsc.server.persist.CharacterStore.FlagChange(fastrsc.server.persist.CharacterStore.Flag.SHADOW_MUTE, shadowMute, fastrsc.server.persist.CharacterStore.FlagMode.SET));
		}
		fastrsc.content.api.util.Elsewhere.change(player, fastrsc.content.api.util.Elsewhere.command(player, targetPlayerUsername, null, null,
			keys, false, "mute", issuerGroup, false, lines), o -> {
			if (o.changed() == fastrsc.server.persist.CharacterStore.Changed.REFUSED) {
				player.message(messagePrefix + "You can not mute a staff member of equal or greater rank.");
				return;
			}
			// The user's other characters online told the target's lines: a deliberate deviation (design §2, D-user-state).
			fastrsc.content.api.util.Elsewhere.tellOtherCharacters(player, targetPlayerUsername, lines);
			if (duration == 0) {
				player.message(messagePrefix + "You have lifted the" + muteText + "mute of " + targetPlayerUsername + ".");
				player.getWorld().getServer().getGameLogger().addQuery(
					StaffLog.elsewhere(player, 0, o, targetPlayerUsername + " had their " + muteText + "mute lifted."));
			} else {
				player.message(messagePrefix + "You have given " + targetPlayerUsername + " a " + minuteText + muteText + "mute.");
				player.getWorld().getServer().getGameLogger().addQuery(
					StaffLog.elsewhere(player, 0, o, targetPlayerUsername + " was given a " + minuteText + muteText + "mute."
						+ (!reason.equals("") ? "Reason: " + reason : "")));
			}
		});
	}

	// Persists a single offline mute value, inserting the cache row if it does not yet exist or updating it otherwise.
	private void persistOfflineMute(Player player, int targetPlayerId, int duration, int muteType) throws GameDatabaseException {
		if (player.getWorld().getServer().getDatabase().checkPlayerMute(targetPlayerId, muteType) == Integer.MIN_VALUE) {
			player.getWorld().getServer().getDatabase().insertPlayerMute(targetPlayerId, duration, muteType);
		} else {
			player.getWorld().getServer().getDatabase().updatePlayerMute(targetPlayerId, duration, muteType);
		}
	}

	// Reads the current mute expiry for an online player for the given mute type. Returns 0 when
	// the player has never been muted of that type.
	private long currentMuteExpiry(Player pl, int muteType) {
		return muteType == GLOBAL_MUTE ? pl.getGlobalMuteExpires() : pl.getMuteExpires();
	}

	// Decides whether a ban/mute is redundant for a player who already has one. The stored value is 0 (none),
	// -1 (permanent), or an epoch-millis expiry for a temp restriction. When lifting (unmute/unban) we only act
	// on players who have something stored. When applying, we skip players already covered by an equal-or-longer
	// restriction, but never skip a temp restriction when upgrading to permanent.
	private boolean isRestrictionRedundant(long existing, long newExpiry, long now, boolean lifting) {
		if (lifting) {
			return existing == 0;
		}
		if (existing == -1) {
			return true;
		}
		if (newExpiry == -1) {
			return false;
		}
		return existing > now && existing >= newExpiry;
	}

	private void setupMute(Player player, String command, String[] args, int muteType, boolean muteAll) {
		final Player targetPlayer = player.getWorld().getPlayer(DataConversions.usernameToHash(args[0]));
		int targetPlayerId = -1;
		String targetPlayerUsername = "";

		if (targetPlayer != null) {
			targetPlayerId = targetPlayer.getID();
			targetPlayerUsername = targetPlayer.getUsername();
			if (targetPlayer == player) {
				player.message(messagePrefix + "You can't mute or unmute yourself");
				return;
			}
			// The website's rank test of a sanction's target, shared (SanctionReach.protects).
			if (fastrsc.server.staff.SanctionReach.protects(player.getGroupID(), targetPlayer.getGroupID())) {
				player.message(messagePrefix + "You can not mute a staff member of equal or greater rank.");
				return;
			}
		} else {
			// Get the targetPlayer's player ID since they aren't logged in
			targetPlayerUsername = args[0].replace('.',' ');
			// The rank test above, on the stored group of a target not online here: a deliberate deviation (design §2, U165).
			if (fastrsc.content.api.util.StaffRank.protects(player, targetPlayerUsername)) {
				player.message(messagePrefix + "You can not mute a staff member of equal or greater rank.");
				return;
			}
			try {
				targetPlayerId = player.getWorld().getServer().getDatabase().playerIdFromUsername(targetPlayerUsername);
				if (targetPlayerId == -1) {
					player.message(messagePrefix + "The player you have specified does not exist");
					return;
				}
			} catch (GameDatabaseException ex) {
				player.message(messagePrefix + "A database error has occurred while looking up the player.");
				LOGGER.catching(ex);
				return;
			}
		}

		int minutes = -1;
		if (args.length >= 2) {
			try {
				minutes = Integer.parseInt(args[1]);
			} catch (NumberFormatException ex) {
				player.message(badSyntaxPrefix + command.toUpperCase() + " [name] [time in minutes, -1 for permanent, 0 to unmute] ...");
				player.message("... (Shadow mute) (Reason)");
				return;
			}
		} else {
			minutes = player.isMod() ? -1 : 60;
		}

		if (!player.isMod()) {
			if (minutes == -1) {
				player.message(messagePrefix + "You are not allowed to mute indefinitely.");
				return;
			}
		}

		if (!player.isMod() && minutes > 10080) {
			player.message(messagePrefix + "You are not allowed to mute that user for more than a week (10,080 minutes).");
			return;
		}

		boolean shadowMute;
		if (args.length >= 3) {
			try {
				shadowMute = DataConversions.parseBoolean(args[2]);
			} catch (NumberFormatException nfe) {
				player.message(badSyntaxPrefix + command.toUpperCase() + " [name] [time in minutes, -1 for permanent, 0 to unmute] ...");
				player.message("... (Shadow mute) (Reason)");
				return;
			}
		} else {
			shadowMute = false;
		}

		String reason;
		if (args.length >= 4) {
			reason = args[3];
		} else {
			reason = "";
		}

		boolean force = false;
		if (args.length >= 5 && args[4].equalsIgnoreCase("f")) {
			force = true;
		}

		// Check if the player is muted for longer
		if (!force && (minutes != -1 && minutes != 0)) {
			long currentMuteExpiration = 0;
			try {
				currentMuteExpiration = player.getWorld().getServer().getDatabase().queryCheckPlayerMute(targetPlayerId, GLOBAL_MUTE);
			} catch (GameDatabaseException ex) {
				LOGGER.catching(ex);
			}

			// Checking if they aren't muted
			if (currentMuteExpiration != 0 && currentMuteExpiration != Integer.MIN_VALUE) {
				long currentMuteDuration = (currentMuteExpiration - player.getWorld().wallTime()) / 60000L;
				if (currentMuteDuration > minutes || currentMuteExpiration == -1) {
					if (currentMuteExpiration != -1) {
						player.playerServerMessage(MessageType.QUEST, targetPlayerUsername + " has already been muted and has " + currentMuteDuration + " minutes remaining");
					} else {
						player.playerServerMessage(MessageType.QUEST, targetPlayerUsername + " has already been permanently muted");
					}
					player.playerServerMessage(MessageType.QUEST, "If you would like to overwrite the current mute");
					player.playerServerMessage(MessageType.QUEST, "Repeat your previous command with an f at the end like so:");
					String prevCommand = "::" + command + " ";
					prevCommand += targetPlayerUsername + " ";
					prevCommand += minutes + " ";
					prevCommand += shadowMute + " ";
					prevCommand += "(reason) ";
					prevCommand += "f";
					player.playerServerMessage(MessageType.QUEST, prevCommand);
					return;
				}
			}
		}

		// A mute the staff member could not give is neither lifted nor shortened by them, forced or not, the named target's
		// on every path, ::muteall's too, read off the game thread and the mute made once it is read: a deliberate deviation (design §2, D-sanction-reach).
		final long askedEnd = minutes == -1 || minutes == 0 ? minutes : player.getWorld().wallTime() + minutes * 60000L;
		final int targetId = targetPlayerId;
		final String targetName = targetPlayerUsername;
		final int asked = minutes;
		fastrsc.content.api.util.StaffRank.mutesOutOfReach(player, List.of(targetName), askedEnd, line -> player.message(messagePrefix + line), held -> {
			if (!held.isEmpty()) {
				player.message(messagePrefix + fastrsc.server.staff.SanctionReach.line(targetName, fastrsc.server.staff.SanctionReach.Kind.MUTE));
				return;
			}
			setupMuteInReach(player, targetPlayer, targetId, targetName, asked, shadowMute, reason, muteType, muteAll);
		});
	}

	private void setupMuteInReach(Player player, Player issuedTarget, int issuedId, String targetPlayerUsername, int minutes, boolean shadowMute,
								  String reason, int muteType, boolean muteAll) {
		// The target as the world holds it once the reach is read, online here or not: a deliberate deviation (design §2, D-sanction-reach).
		final Player targetPlayer = player.getWorld().getPlayer(DataConversions.usernameToHash(targetPlayerUsername));
		final int targetPlayerId;
		if (targetPlayer != null) {
			targetPlayerId = targetPlayer.getID();
		} else if (issuedTarget == null) {
			targetPlayerId = issuedId;
		} else {
			try {
				targetPlayerId = player.getWorld().getServer().getDatabase().playerIdFromUsername(targetPlayerUsername);
			} catch (GameDatabaseException ex) {
				player.message(messagePrefix + "A database error has occurred while looking up the player.");
				LOGGER.catching(ex);
				return;
			}
		}
		// For a single mute we action the named target directly. For muteAll the target is processed together
		// with its related accounts below, so it is subject to the same "already covered" skip logic.
		if (!muteAll) {
			mute(player, targetPlayer, targetPlayerId, targetPlayerUsername, minutes, shadowMute, reason, muteType);
		}

		if (muteAll) {
			long muteExpireTimestamp = (minutes == -1) ? -1 : (player.getWorld().wallTime() + minutes * 60000L);
			try {
				PlayerIps playerIps = player.getWorld().getServer().getDatabase().playerIps(targetPlayerUsername);

				// Normalize localhost and fallback IPs
				playerIps.creationIp = stripPort(playerIps.creationIp);
				playerIps.loginIp = stripPort(playerIps.loginIp);
				boolean localCreationIp = playerIps.creationIp.equals("127.0.0.1");
				boolean localLoginIp = playerIps.loginIp.equals("127.0.0.1");
				boolean neverLoggedIn = playerIps.loginIp.equals("0.0.0.0");
				final String targetPlayerUsernameLambda = targetPlayerUsername;

				if ((localCreationIp && localLoginIp) || (localCreationIp && neverLoggedIn)) {
					// No linkable IP, so there are no related accounts to process; action the named target directly.
					mute(player, targetPlayer, targetPlayerId, targetPlayerUsername, minutes, shadowMute, reason, muteType);
					player.getWorld().getServer().getGameEventHandler().add(new ImmediateEvent(player.getWorld(), "MuteAll Localhost Check") {
						@Override
						public void action() {
							player.message(messagePrefix + targetPlayerUsernameLambda + " was a webclient-only player.");
						}
					});
					return;
				} else if (localCreationIp) {
					playerIps.creationIp = playerIps.loginIp;
				} else if (localLoginIp || neverLoggedIn) {
					playerIps.loginIp = playerIps.creationIp;
				}

				List<LinkedPlayer> linkedPlayers = new ArrayList<>(Arrays.asList(
					player.getWorld().getServer().getDatabase().linkedPlayers(playerIps.loginIp, playerIps.creationIp)
				));

				// linkedPlayers can return the same account more than once (it matches against both the login and
				// creation IP), so de-duplicate by username to avoid processing or listing the same player twice.
				Set<String> seenUsernames = new HashSet<>();
				List<String> uniqueUsernames = new ArrayList<>();
				List<String> skippedStaffUsernames = new ArrayList<>();
				for (LinkedPlayer lp : linkedPlayers) {
					if (!seenUsernames.add(lp.username.toLowerCase())) {
						continue;
					}
					// Never action a staff account of the issuer's rank or above (a lower group_id is a higher rank).
					// Upstream skips only a higher rank (PlayerModerator.java:560); equal is skipped as ::mute refuses it (PlayerModerator.java:409-412): a deliberate deviation (design §2, D-staff-rank-checks).
					if (fastrsc.server.staff.SanctionReach.protects(player.getGroupID(), lp.group_id)) {
						skippedStaffUsernames.add(lp.username);
						continue;
					}
					uniqueUsernames.add(lp.username);
				}

				long now = player.getWorld().wallTime();
				List<String> affectedUsernames = new ArrayList<>();
				List<String> skippedUsernames = new ArrayList<>();

				// A linked account's mute the staff member could not give is neither lifted nor shortened by them, and is
				// skipped, read off the game thread and the rest made once it is read: a deliberate deviation (design §2, D-sanction-reach).
				fastrsc.content.api.util.StaffRank.mutesOutOfReach(player, uniqueUsernames, muteExpireTimestamp, line -> player.message(messagePrefix + line), outOfReach -> {
				try {
					uniqueUsernames.removeIf(username -> {
						if (outOfReach.contains(username.toLowerCase(java.util.Locale.ROOT))) {
							skippedUsernames.add(username);
							return true;
						}
						return false;
					});

					// Mute/unmute any related accounts that happen to be online, skipping those already covered by an
					// equal-or-stronger mute. Online mutes are applied to the live player; offline ones are batched below.
					List<String> offlineUsernames = new ArrayList<>();
					List<String> elsewhereUsernames = new ArrayList<>();
					for (String username : uniqueUsernames) {
						Player pl = player.getWorld().getPlayer(DataConversions.usernameToHash(username));
						// A linked account online on another world takes the online path there: a deliberate deviation (design §2, D-account-target-elsewhere).
						if (pl == null && fastrsc.content.api.util.Elsewhere.online(player, username)) {
							elsewhereUsernames.add(username);
							continue;
						}
						if (pl == null) {
							offlineUsernames.add(username);
							continue;
						}
						long existing = currentMuteExpiry(pl, muteType);
						if (isRestrictionRedundant(existing, muteExpireTimestamp, now, minutes == 0)) {
							skippedUsernames.add(pl.getUsername());
						} else {
							mute(player, pl, pl.getDatabaseID(), pl.getUsername(), minutes, shadowMute, reason, muteType);
							affectedUsernames.add(pl.getUsername());
						}
					}

					Map<String, Long> existingMutes = player.getWorld().getServer().getDatabase()
						.queryCheckPlayerMutesByUsernames(offlineUsernames, muteType);

					// The linked accounts online on another world, each skipped on its stored mute or muted as one online,
					// its lines once the mute is made: a deliberate deviation (design §2, D-account-target-elsewhere).
					if (!elsewhereUsernames.isEmpty()) {
						Map<String, Long> elsewhereMutes = player.getWorld().getServer().getDatabase()
							.queryCheckPlayerMutesByUsernames(elsewhereUsernames, muteType);
						for (String username : elsewhereUsernames) {
							Long existing = elsewhereMutes.get(username.toLowerCase());
							if (minutes == 0 ? existing == null : existing != null && isRestrictionRedundant(existing, muteExpireTimestamp, now, false)) {
								skippedUsernames.add(username);
							} else {
								// No rank test but the loop's, as upstream's mute of a linked account has none (:560-563).
								muteElsewhere(player, username, minutes, shadowMute, reason, muteType, null);
								affectedUsernames.add(username);
							}
						}
					}

					// Split the remaining (offline) accounts into those that need a mute row updated, those that need one
					// inserted, and those we skip because they are already covered by an equal-or-stronger mute.
					List<String> updateUsernames = new ArrayList<>();
					List<String> insertUsernames = new ArrayList<>();
					for (String username : offlineUsernames) {
						String lower = username.toLowerCase();
						if (minutes == 0) {
							// Unmute: only lift accounts that actually have a mute stored.
							if (existingMutes.containsKey(lower)) {
								updateUsernames.add(lower);
								affectedUsernames.add(username);
							} else {
								skippedUsernames.add(username);
							}
							continue;
						}
						if (!existingMutes.containsKey(lower)) {
							insertUsernames.add(lower);
							affectedUsernames.add(username);
							continue;
						}
						if (isRestrictionRedundant(existingMutes.get(lower), muteExpireTimestamp, now, false)) {
							skippedUsernames.add(username);
						} else {
							updateUsernames.add(lower);
							affectedUsernames.add(username);
						}
					}

					player.getWorld().getServer().getDatabase().batchUpdatePlayerMutes(updateUsernames, muteExpireTimestamp, muteType);
					player.getWorld().getServer().getDatabase().queryBatchInsertPlayerMutes(insertUsernames, muteExpireTimestamp, muteType);

					// A regular mute also covers global chat (mirrors Player.setMuteExpires, which writes both keys), so
					// keep the global mute value in sync for these offline accounts too. Otherwise an offline regular
					// unmute would leave a stale global_mute behind and the force-check (which reads global_mute) would
					// later report the player as still muted.
					if (muteType == REGULAR_MUTE) {
						List<String> changedUsernames = new ArrayList<>();
						changedUsernames.addAll(updateUsernames);
						changedUsernames.addAll(insertUsernames);
						if (!changedUsernames.isEmpty()) {
							Map<String, Long> existingGlobalMutes = player.getWorld().getServer().getDatabase()
								.queryCheckPlayerMutesByUsernames(changedUsernames, GLOBAL_MUTE);
							List<String> globalUpdateUsernames = new ArrayList<>();
							List<String> globalInsertUsernames = new ArrayList<>();
							for (String changed : changedUsernames) {
								if (existingGlobalMutes.containsKey(changed.toLowerCase())) {
									globalUpdateUsernames.add(changed.toLowerCase());
								} else {
									globalInsertUsernames.add(changed.toLowerCase());
								}
							}
							player.getWorld().getServer().getDatabase().batchUpdatePlayerMutes(globalUpdateUsernames, muteExpireTimestamp, GLOBAL_MUTE);
							player.getWorld().getServer().getDatabase().queryBatchInsertPlayerMutes(globalInsertUsernames, muteExpireTimestamp, GLOBAL_MUTE);
						}
					}

					player.message(messagePrefix + affectedUsernames.size() + " account(s) related to " + targetPlayerUsername + " have been " + (minutes == 0 ? "unmuted." : "muted.")
						+ (skippedUsernames.isEmpty() ? "" : " (" + skippedUsernames.size() + " skipped)")
						+ (skippedStaffUsernames.isEmpty() ? "" : " (" + skippedStaffUsernames.size() + " staff skipped)"));

					String muteText = muteType == GLOBAL_MUTE ? " global " : " ";
					String minuteText = minutes == -1 ? "permanent " : (minutes == 0 ? "" : minutes + " minute ");

					String actionText = (minutes == 0)
						? " had their" + muteText + "mute lifted."
						: " was given a " + minuteText + muteText + "mute.";

					String suffix = (reason != null && !reason.isEmpty()) ? " Reason: " + reason : "";

					// Log the full list to the console/file.
					LOGGER.info("[MUTEALL] " + player.getUsername() + " " + (minutes == 0 ? "unmuted" : "muted") + " all related to " + targetPlayerUsername
						+ " Affected (" + affectedUsernames.size() + "): " + affectedUsernames
						+ (skippedUsernames.isEmpty() ? "" : " Skipped already " + (minutes == 0 ? "unmuted" : "muted") + " (" + skippedUsernames.size() + "): " + skippedUsernames)
						+ (skippedStaffUsernames.isEmpty() ? "" : " Skipped staff of equal or greater rank (" + skippedStaffUsernames.size() + "): " + skippedStaffUsernames));

					// Log the full affected list to the staff commands Discord channel.
					String discordMsg = (minutes == 0 ? "unmuted " : "muted ") + affectedUsernames.size() + " account(s) related to " + targetPlayerUsername
						+ (muteType == GLOBAL_MUTE ? " (global)" : "")
						+ (affectedUsernames.isEmpty() ? "" : " Affected: " + String.join(", ", affectedUsernames))
						+ (skippedUsernames.isEmpty() ? "" : " | Skipped already " + (minutes == 0 ? "unmuted" : "muted") + ": " + String.join(", ", skippedUsernames))
						+ (skippedStaffUsernames.isEmpty() ? "" : " | Skipped staff: " + String.join(", ", skippedStaffUsernames));
					if (player.getWorld().getServer().getDiscordService() != null) {
						player.getWorld().getServer().getDiscordService().staffActionLog(player, discordMsg);
					}

					// Loop through each offline player and log individually (database row per player could get laggy, except we run the queries on the database logger thread so it should be fine)
					List<String> allLogged = new ArrayList<>();
					allLogged.addAll(updateUsernames);
					allLogged.addAll(insertUsernames);
					for (String username : allLogged) {
						String msg = username + actionText + suffix;
						player.getWorld().getServer().getGameLogger().addQuery(
							new StaffLog(player, 0, null, msg));
					}

					boolean noBox = !player.getClientLimitations().supportsMessageBox;

					StringBuilder builder = new StringBuilder();
					builder.append((minutes == 0 ? "@gre@Unmuted:@whi@ " : "@red@Muted:@whi@ "));

					for (int i = 0; i < affectedUsernames.size(); i++) {
						String name = affectedUsernames.get(i);
						builder.append(name);
						if (i != affectedUsernames.size() - 1) {
							builder.append("@whi@, ");
						}
						final String msg = builder.toString();
						if (noBox) {
							player.getWorld().getServer().getGameEventHandler().add(new ImmediateEvent(player.getWorld(), "MuteAll Player List") {
								@Override
								public void action() {
									player.playerServerMessage(MessageType.QUEST, msg);
								}
							});
							builder.setLength(0);
						}
					}

					if (!noBox) {
						player.getWorld().getServer().getGameEventHandler().add(new ImmediateEvent(player.getWorld(), "MuteAll Box") {
							@Override
							public void action() {
								ActionSender.sendBox(player, builder.toString(), affectedUsernames.size() >= 8);
							}
						});
					}

				} catch (GameDatabaseException ex) {
					player.message(messagePrefix + "A database error occurred while muting related accounts.");
					LOGGER.catching(ex);
				}
				});
			} catch (GameDatabaseException ex) {
				player.message(messagePrefix + "A database error occurred while muting related accounts.");
				LOGGER.catching(ex);
			}
		}
	}

	private void unmutePlayerGlobal(Player player, String command, String[] args) {
		if (args.length < 1) {
			player.message(badSyntaxPrefix + command.toUpperCase() + " [name]");
			return;
		}
		mutePlayerGlobal(player, command, new String[]{ args[0], "0" });
	}

	private void mutePlayerGlobal(Player player, String command, String[] args) {
		if (args.length < 1) {
			player.message(badSyntaxPrefix + command.toUpperCase() + " [name] [time in minutes, -1 for permanent, 0 to unmute] ...");
			player.message("... (Shadow mute) (Reason)");
			return;
		}

		setupMute(player, command, args, GLOBAL_MUTE, false);
	}

	private void unmutePlayer(Player player, String command, String[] args) {
		if (args.length < 1) {
			player.message(badSyntaxPrefix + command.toUpperCase() + " [name]");
			return;
		}
		mutePlayer(player, command, new String[]{ args[0], "0" });
	}

	private void mutePlayer(Player player, String command, String[] args) {
		if (args.length < 1) {
			player.message(badSyntaxPrefix + command.toUpperCase() + " [name] [time in minutes, -1 for permanent, 0 to unmute] ...");
			player.message("... (Shadow mute) (Reason)");
			return;
		}

		setupMute(player, command, args, REGULAR_MUTE, false);
	}

	private void mutePlayersByRelatedIps(Player player, String command, String[] args) {
		if (args.length < 1) {
			player.message(badSyntaxPrefix + command.toUpperCase() + " [name] [time in minutes, -1 for permanent, 0 to unmute] ...");
			player.message("... (Shadow mute) (Reason)");
			return;
		}

		setupMute(player, command, args, REGULAR_MUTE, true);
	}

	private void unmutePlayersByRelatedIps(Player player, String command, String[] args) {
		if (args.length < 1) {
			player.message(badSyntaxPrefix + command.toUpperCase() + " [name]");
			return;
		}

		// Override args with time = 0 (unmute)
		String[] newArgs = new String[]{ args[0], "0" };
		setupMute(player, command, newArgs, REGULAR_MUTE, true);
	}

	private void showPlayerAlertBox(Player player, String command, String[] args) {
		StringBuilder message = new StringBuilder();
		if (args.length > 0) {
			Player targetPlayer = player.getWorld().getPlayer(DataConversions.usernameToHash(args[0]));

			if (targetPlayer != null) {
				for (int i = 1; i < args.length; i++)
					message.append(args[i]).append(" ");
				if (targetPlayer.getClientLimitations().supportsMessageBox) {
					ActionSender.sendBox(targetPlayer, "@yel@Alert from a Moderator:%@whi@ " + message, false);
				}
				targetPlayer.playerServerMessage(MessageType.QUEST, "@gre@Moderator:@whi@ " + message);
				player.message(messagePrefix + "Alerted " + targetPlayer.getUsername());
			} else
				player.message(messagePrefix + "Invalid name or player is not online");
		} else
			player.message(badSyntaxPrefix + command.toUpperCase() + " [name] [message]");
	}

	private void setIcon(Player player, String[] args) {
		int icon = -1;
		try {
			icon = Integer.parseInt(args[0]);
		} catch (Exception e) {
			player.message("Could not parse integer.");
			player.message("Usage: @mag@::set_icon [integer]");
		}
		player.preferredIcon = icon;
	}

	private void setRedHat(Player player) {
		player.updateWornItems(ZAMORAK_WIZARDSHAT); // unobtainable zamorak hat sprite, used by gnomeish peoples
		player.updateWornItems(ZAMORAK_MONK_ROBE);
		player.updateWornItems(ZAMORAK_MONK_SKIRT);
		player.getUpdateFlags().setAppearanceChanged(true);
	}

	private void setRobes(Script script, Player player, String[] args) {
		if (args.length == 0) {
			mes(script, "Usage: @mag@::setRobes [colour description] (username)");
			// A deliberate deviation (design §2, U80): upstream goes on to read args[0] and throws.
			return;
		}

		Player affectedPlayer = player;
		if (args.length > 1) {
			if (player.isAdmin()) {
				affectedPlayer = player.getWorld().getPlayer(DataConversions.usernameToHash(args[1]));
				if (affectedPlayer == null) {
					mes(script, "Couldn't find that player.");
					return;
				}
			} else {
				mes(script, "Sorry, but only admins may bestow special robes for other players.");
				return;
			}
		}

		String colourName = args[0].trim().toLowerCase();
		switch (colourName) {
			case "red":
			case "zamorak":
			case "zammy":
				affectedPlayer.updateWornItems(ZAMORAK_WIZARDSHAT);
				affectedPlayer.updateWornItems(ZAMORAK_MONK_ROBE);
				affectedPlayer.updateWornItems(ZAMORAK_MONK_SKIRT);
				break;
			case "blue":
			case "wizard":
				affectedPlayer.updateWornItems(WIZARDSHAT);
				affectedPlayer.updateWornItems(WIZARDS_ROBE);
				affectedPlayer.updateWornItems(BLUE_SKIRT);

				break;
			case "darkwizard":
			case "blackwizard":
			case "grey":
			case "gray":
				affectedPlayer.updateWornItems(DARKWIZARDSHAT);
				affectedPlayer.updateWornItems(DARKWIZARDS_ROBE);
				affectedPlayer.updateWornItems(BLACK_SKIRT);
				break;

			case "monk":
			case "brown":
			case "sara":
			case "saradomin":
				affectedPlayer.updateWornItems(BALD_HEAD);
				affectedPlayer.updateWornItems(SARADOMIN_MONK_ROBE);
				affectedPlayer.updateWornItems(SARADOMIN_MONK_SKIRT);
				break;

			case "pink":
			case "gnomepink":
			case "gnomered":
				affectedPlayer.updateWornItems(PASTEL_PINK_GNOMESHAT);
				affectedPlayer.updateWornItems(PASTEL_PINK_GNOME_TOP);
				affectedPlayer.updateWornItems(PASTEL_PINK_GNOME_SKIRT);
				break;

			case "green":
			case "gnomegreen":
				affectedPlayer.updateWornItems(PASTEL_GREEN_GNOMESHAT);
				affectedPlayer.updateWornItems(PASTEL_GREEN_GNOME_TOP);
				affectedPlayer.updateWornItems(PASTEL_GREEN_GNOME_SKIRT);
				break;

			case "purple":
			case "gnomeblue":
			case "gnomepurple":
				affectedPlayer.updateWornItems(PASTEL_BLUE_GNOMESHAT);
				affectedPlayer.updateWornItems(PASTEL_BLUE_GNOME_TOP);
				affectedPlayer.updateWornItems(PASTEL_BLUE_GNOME_SKIRT);
				break;

			case "yellow":
			case "gnomeyellow":
			case "canary":
				affectedPlayer.updateWornItems(PASTEL_YELLOW_GNOMESHAT);
				affectedPlayer.updateWornItems(PASTEL_YELLOW_GNOME_TOP);
				affectedPlayer.updateWornItems(PASTEL_YELLOW_GNOME_SKIRT);
				break;

			case "gnomelightblue":
			case "gnomecyan":
			case "gnometurquoise":
			case "lightblue":
			case "turquoise":
			case "cyan":
				affectedPlayer.updateWornItems(PASTEL_CYAN_GNOMESHAT);
				affectedPlayer.updateWornItems(PASTEL_CYAN_GNOME_TOP);
				affectedPlayer.updateWornItems(PASTEL_CYAN_GNOME_SKIRT);
				break;

			case "fullwhite":
				affectedPlayer.updateWornItems(CHEFS_HAT); // the only white hat, other than armour
			case "white":
			case "guthix":
			case "druid":
				affectedPlayer.updateWornItems(DRUID_ROBE);
				affectedPlayer.updateWornItems(DRUID_SKIRT);
				break;

			case "pitchblack":
			case "black":
			case "shadowwarrior":
				affectedPlayer.updateWornItems(SHADOW_WARRIOR_ROBE);
				affectedPlayer.updateWornItems(SHADOW_WARRIOR_SKIRT);
				break;

			case "mourner":
				affectedPlayer.updateWornItems(GAS_MASK);
				affectedPlayer.updateWornItems(LEATHER_ARMOUR);
				affectedPlayer.updateWornItems(MOURNER_LEGS);
				break;

			case "disable":
			case "none":
			case "reset":
				restoreHumanity(script, affectedPlayer);
				break;
			default:
				mes(script, "don't know that one, sorry.");
		}

		affectedPlayer.getUpdateFlags().setAppearanceChanged(true);
	}

	private void becomeNpc(Script script, Player player, String[] args) {
		if (args.length == 0) {
			mes(script, "Usage: @mag@::becomeNpc [npc name] (position) (username)");
			// A deliberate deviation (design §2, U80): upstream goes on to read args[0] and throws.
			return;
		}
		String npcName = args[0].trim().toLowerCase();
		int pos = AppearanceId.SLOT_NPC;
		if (args.length > 1) {
			try {
				pos = Integer.parseInt(args[1]);
			} catch (NumberFormatException e) {
				switch (args[1].trim().toLowerCase()) {
					case "head":
						pos = AppearanceId.SLOT_HEAD;
						break;
					case "shirt":
						pos = AppearanceId.SLOT_SHIRT;
						break;
					case "pants":
						pos = AppearanceId.SLOT_PANTS;
						break;
					case "shield":
						pos = AppearanceId.SLOT_SHIELD;
						break;
					case "weapon":
						pos = AppearanceId.SLOT_WEAPON;
						break;
					case "hat":
						pos = AppearanceId.SLOT_HAT;
						break;
					case "body":
						pos = AppearanceId.SLOT_BODY;
						break;
					case "legs":
						pos = AppearanceId.SLOT_LEGS;
						break;
					case "gloves":
						pos = AppearanceId.SLOT_GLOVES;
						break;
					case "boots":
						pos = AppearanceId.SLOT_BOOTS;
						break;
					case "amulet":
						pos = AppearanceId.SLOT_AMULET;
						break;
					case "cape":
						pos = AppearanceId.SLOT_CAPE;
						break;
				}
			}
		}

		Player affectedPlayer = player;
		if (args.length > 2) {
			if (player.isAdmin()) {
				affectedPlayer = player.getWorld().getPlayer(DataConversions.usernameToHash(args[2]));
				if (affectedPlayer == null) {
					mes(script, "Couldn't find that player.");
					return;
				}
			} else {
				mes(script, "Sorry, but only admins may bestow NPC appearances for other players.");
				return;
			}
		}

		switch (npcName) {
			case "rat":
				updateAppearanceToNpc(script, affectedPlayer, RAT, pos);
				break;
			case "demon":
			case "greaterdemon":
			case "lesserdemon":
			case "imp":
				updateAppearanceToNpc(script, affectedPlayer, DEMON, pos);
				break;
			case "spider":
				updateAppearanceToNpc(script, affectedPlayer, SPIDER, pos);
				break;
			case "redspider":
				updateAppearanceToNpc(script, affectedPlayer, RED_SPIDER, pos);
				break;
			case "camel":
				updateAppearanceToNpc(script, affectedPlayer, CAMEL, pos);
				break;
			case "cow":
				updateAppearanceToNpc(script, affectedPlayer, COW, pos);
				break;
			case "sheep":
			case "chomp":
			case "bheep":
				updateAppearanceToNpc(script, affectedPlayer, SHEEP, pos); // I think the only NPC without fighting animations
				break;
			case "unicorn":
				updateAppearanceToNpc(script, affectedPlayer, UNICORN, pos);
				break;
			case "bear":
				updateAppearanceToNpc(script, affectedPlayer, BEAR, pos);
				break;
			case "chicken":
				updateAppearanceToNpc(script, affectedPlayer, CHICKEN, pos);
				break;
			case "armedskeleton":
				player.updateWornItems(SKELETON_SCIMITAR_AND_SHIELD);
			case "skeleton":
				updateAppearanceToNpc(script, affectedPlayer, SKELETON, pos);
				break;
			case "armedzombie":
				player.updateWornItems(ZOMBIE_AXE);
			case "zombie":
				updateAppearanceToNpc(script, affectedPlayer, ZOMBIE, pos);
				break;
			case "ghost":
				updateAppearanceToNpc(script, affectedPlayer, GHOST, pos);
				break;
			case "bat":
				updateAppearanceToNpc(script, affectedPlayer, BAT, pos);
				break;
			case "armedgoblin":
				player.updateWornItems(GOBLIN_SPEAR);
			case "goblin":
				updateAppearanceToNpc(script, affectedPlayer, GOBLIN, pos);
				break;
			case "redgoblin":
				updateAppearanceToNpc(script, affectedPlayer, GOBLIN_WITH_RED_ARMOUR, pos);
				break;
			case "greengoblin":
				updateAppearanceToNpc(script, affectedPlayer, GOBLIN_WITH_GREEN_ARMOUR, pos);
				break;
			case "scorpion":
				updateAppearanceToNpc(script, affectedPlayer, SCORPION, pos);
				break;
			case "elvarg":
			case "greendragon":
				updateAppearanceToNpc(script, affectedPlayer, ELVARG, pos);
				break;
			case "reddragon":
				updateAppearanceToNpc(script, affectedPlayer, RED_DRAGON, pos);
				break;
			case "bluedragon":
				updateAppearanceToNpc(script, affectedPlayer, BLUE_DRAGON, pos);
				break;
			case "whitewolf":
				updateAppearanceToNpc(script, affectedPlayer, WHITE_WOLF, pos);
				break;
			case "greywolf":
			case "graywolf":
			case "wolf":
				updateAppearanceToNpc(script, affectedPlayer, GREY_WOLF, pos);
				break;
			case "firebird":
			case "firechicken":
				updateAppearanceToNpc(script, affectedPlayer, FIREBIRD, pos);
				break;

			case "guarddog":
			case "brownwolf":
				updateAppearanceToNpc(script, affectedPlayer, GUARD_DOG, pos);
				break;

			case "icespider":
			case "bluespider":
				updateAppearanceToNpc(script, affectedPlayer, ICE_SPIDER, pos);
				break;

			case "blackdemon":
				updateAppearanceToNpc(script, affectedPlayer, BLACK_DEMON, pos);
				break;
			case "blackdragon":
				updateAppearanceToNpc(script, affectedPlayer, BLACK_DRAGON, pos);
				break;
			case "poisonspider":
				updateAppearanceToNpc(script, affectedPlayer, POISON_SPIDER, pos);
				break;
			case "shadowwolf":
			case "blackwolf":
			case "hellhound":
			case "marwolf":
				updateAppearanceToNpc(script, affectedPlayer, HELLHOUND, pos);
				break;
			case "blackunicorn":
				updateAppearanceToNpc(script, affectedPlayer, BLACK_UNICORN, pos);
				break;
			case "darkreddemon":
			case "chronozon":
				updateAppearanceToNpc(script, affectedPlayer, CHRONOZON, pos);
				break;
			case "shadowspider":
			case "blackspider":
				updateAppearanceToNpc(script, affectedPlayer, SHADOW_SPIDER, pos);
				break;
			case "dungeonrat":
			case "lightrat":
				updateAppearanceToNpc(script, affectedPlayer, DUNGEON_RAT, pos);
				break;
			case "junglespider":
				updateAppearanceToNpc(script, affectedPlayer, JUNGLE_SPIDER, pos);
				break;
			case "souless":
			case "soulless":
				updateAppearanceToNpc(script, affectedPlayer, SOULESS, pos);
				break;
			case "desertwolf":
				updateAppearanceToNpc(script, affectedPlayer, DESERT_WOLF, pos);
				break;
			case "junglewolf":
			case "karamjawolf":
				updateAppearanceToNpc(script, affectedPlayer, KARAMJA_WOLF, pos);
				break;
			case "oomliebird":
				updateAppearanceToNpc(script, affectedPlayer, OOMLIE_BIRD, pos);
				break;
			case "bigbunny":
			case "bigbun":
			case "bigrabbit":
			case "bigchungus":
				updateAppearanceToNpc(script, affectedPlayer, BUNNY, pos);
				break;
			case "duck":
			case "mallard":
				updateAppearanceToNpc(script, affectedPlayer, DUCK, pos);
				break;
			case "bunny":
			case "bun":
			case "rabbit":
				updateAppearanceToNpc(script, affectedPlayer, BUNNY_MORPH, pos);
				break;
			case "egg":
				updateAppearanceToNpc(script, affectedPlayer, EGG_MORPH, pos);
				break;
			case "logg":
				updateAppearanceToScenery(affectedPlayer, 8); // pile of logs
				break;
			case "kenix":
				updateAppearanceToScenery(affectedPlayer, 407); // scary tree
				break;

			case "disable":
			case "none":
			case "reset":
				restoreHumanity(script, affectedPlayer);
				break;
			default:
				// didn't match any special non-humanoid monsters
				try {
					NpcId npcId = NpcId.getByName(npcName);
					int id = npcId.id();
					if (npcId == NpcId.NOBODY) {
						id = Integer.parseInt(npcName);
					}
					if (id > player.getClientLimitations().maxNpcId) {
						player.message("Your client might not support this NPC.");
					}
					// A deliberate deviation (design §2, U78): the definition alone. Upstream makes an NPC for it, which stays
					// in the region at (0, 0) with its stat restoration for good (PlayerModerator.java:1202, Npc.java:137).
					NPCDef theNpc = player.getWorld().getServer().getEntityHandler().getNpcDef(id);
					player.message("Transforming into " + theNpc.getName());
					restoreHumanity(script, affectedPlayer);

					affectedPlayer.getSettings().getAppearance().setNpcAppearance(theNpc);
					boolean swapWeaponShield = false;
					for (int p = 0; p < 12; p++) {
						if (theNpc.getSprite(p) + 1 >= 0 && theNpc.getSprite(p) <= player.getClientLimitations().maxAnimationId) {
							// Some NPCs authentically have their weapon & shield sprites in the wrong positions.
							// We can look up the animation IDs individually to see where they should go
							int wieldPosition = p;
							if (p == AppearanceId.SLOT_WEAPON || p == AppearanceId.SLOT_SHIELD) {
								AppearanceId appearanceId = AppearanceId.getById(theNpc.getSprite(p) + 1);
								if (appearanceId != NOTHING) {
									if (appearanceId.getSuggestedWieldPosition() != p) {
										swapWeaponShield = true;
										wieldPosition = appearanceId.getSuggestedWieldPosition();
									}
								}
							}

							// update worn items (if not overwriting weapon with shield that doesn't exist)
							if (!(p == AppearanceId.SLOT_WEAPON && swapWeaponShield && theNpc.getSprite(p) == -1)) {
								affectedPlayer.updateWornItems(wieldPosition, theNpc.getSprite(p) + 1);
							}
						}
					}
				} catch (Exception e) {
					player.message("Could not find an npc named " + npcName);
				}
		}
		affectedPlayer.getUpdateFlags().setAppearanceChanged(true);
	}

	private void updateAppearanceToScenery(Player targetedPlayer, int sceneryId) {
		// match permission level of ::robject
		if (!targetedPlayer.isDev()) return;

		// ::norender
		for (int i = 0; i < 12; i++) {
			targetedPlayer.updateWornItems(i, 0);
		}

		// set sceneryId for use when moving
		targetedPlayer.setSceneryMorph(sceneryId);

		// register scenery @ standing location (since targeted player has not moved yet)
		final GameObject existingObject = targetedPlayer.getViewArea().getGameObject(targetedPlayer.getLocation());
		if (existingObject == null || existingObject.getType() == 0) {
			final GameObject newObject = new GameObject(targetedPlayer.getWorld(), targetedPlayer.getLocation(), sceneryId, 0, 0);
			targetedPlayer.getWorld().registerGameObject(newObject);
		}
	}

	private void updateAppearanceToNpc(Script script, Player player, AppearanceId appearanceId, int wieldPosition) {
		if (wieldPosition == SLOT_ANY) {
			mes(script, "Don't know where to wield it, sorry");
			return;
		}
		int id = appearanceId.id();
		if (player.isUsing38CompatibleClient() || player.isUsing39CompatibleClient()) {
			id = AppearanceRetroConverter.convert(appearanceId.id());
		}
		if (id > player.getClientLimitations().maxAnimationId || id == 0) {
			mes(script, "Your client doesn't know about that NPC.");
			return;
		}
		player.resetSceneryMorph();
		if (wieldPosition == SLOT_NPC) {
			for (int pos = 0; pos < 12; pos++) {
				if (pos != SLOT_WEAPON) {
					player.updateWornItems(pos, NOTHING);
				}
			}
			player.updateWornItems(SLOT_BODY, appearanceId);
			return;
		}
		player.updateWornItems(wieldPosition, appearanceId);
		player.getUpdateFlags().setAppearanceChanged(true);
	}

	private void becomeGod(Script script, Player player) {
		if (player.isLain()) {
			player.message("You are already god.");
			return;
		}

		// TODO: God could be more sophisticated
		for (int i = 0; i < 12; i++) {
			player.updateWornItems(i, random(script, 124, 180));
		}
		player.getUpdateFlags().setAppearanceChanged(true);

		speakTongues(script, player, 1);
	}

	private void speakTongues(Script script, Player player, int state) {
		boolean lastTongues = player.speakTongues;
		switch (state) {
			case 0:
				player.speakTongues = false;
				break;
			case 1:
				player.speakTongues = true;
				break;
			default:
				player.speakTongues = !player.speakTongues;
		}

		if (player.speakTongues != lastTongues) {
			if (player.speakTongues) {
				final String tongue;
				try (Scope scope = Rng.scope(Streams.TONGUES, player)) {
					tongue = DataConversions.speakTongues(script, "You are now speaking in the tongue of the gods.");
				}
				mes(script, tongue);
			} else {
				mes(script, "You are now speaking in the mortal tongue.");
			}
		}
	}

	private void restoreHumanity(Script script, Player player) {
		speakTongues(script, player, 0);
		player.exitMorph();
		player.resetSceneryMorph();
	}

	private void restoreHumanity(Script script, Player player, String[] args) {
		if (args.length > 0) {
			if (player.isAdmin()) {
				Player affectedPlayer = player.getWorld().getPlayer(DataConversions.usernameToHash(args[0]));
				if (affectedPlayer == null) {
					mes(script, "Couldn't find that player.");
					return;
				}
				restoreHumanity(script, affectedPlayer);
			} else {
				mes(script, "Sorry, but you must be an admin to restore the humanity of others.");
			}
		} else {
			restoreHumanity(script, player);
		}

	}

	private void uptime(Player player) {
		final fastrsc.content.api.Server server = player.getWorld().getServer();
		// A lockstep server's uptime is its game time since tick 0, which a replay reproduces.
		long uptimeInMillis = server.getConfig().LOCKSTEP
			? server.gameTime() - server.getGameEpoch()
			: (System.nanoTime() - server.getServerStartedTime()) / 1_000_000;
		String formattedUptime = StringUtil.convertLongToShortDuration(uptimeInMillis, player.isAdmin());
		player.message("The server has been online for " + formattedUptime);
	}
}
