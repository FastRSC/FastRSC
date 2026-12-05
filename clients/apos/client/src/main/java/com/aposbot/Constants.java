package com.aposbot;

import com.aposbot.utility.BobRand;

import javax.imageio.ImageIO;
import java.awt.*;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.List;
import java.util.Properties;
import java.util.Random;

public final class Constants {
	/**
	 * The folder of bot.jar, which holds what ships with it: assets, lib and the compiled scripts. The user's own
	 * files, accounts, screenshots, script sources and scripts of their own, are in {@link #PATH_USER}; the two are one
	 * folder unless the fastrsc launcher starts it.
	 */
	public static final Path PATH_INSTALL = install();

	/**
	 * The folder of the user's own files: the fastrsc launcher's {@code fastrsc.folder} ({@code ~/FastRSC/APOS}), else
	 * the working directory. What one session writes for itself, the sleep word's image among it, stays in the working
	 * directory, which the launcher makes one of each account's.
	 */
	public static final Path PATH_USER = Paths.get(System.getProperty("fastrsc.folder", ""));

	public static final Path PATH_ASSET = PATH_INSTALL.resolve("assets");

	public static final Path PATH_CONTENT = PATH_ASSET.resolve("content");
	public static final Path PATH_ICON = PATH_ASSET.resolve("icon");
	public static final Path PATH_LOGO = PATH_ASSET.resolve("logo");
	public static final Path PATH_MAP = PATH_ASSET.resolve("map");
	public static final Path PATH_SLEEP = PATH_ASSET.resolve("sleep");

	public static final Path PATH_LIB = PATH_INSTALL.resolve("lib");
	public static final Path PATH_ACCOUNT = PATH_USER.resolve("accounts");
	public static final Path PATH_SCREENSHOT = PATH_USER.resolve("screenshots");
	public static final Path PATH_SCRIPT = PATH_USER.resolve(Paths.get("script", "out"));
	public static final Path PATH_SCRIPT_INSTALLED = PATH_INSTALL.resolve(Paths.get("script", "out"));
	public static final Path PATH_SCRIPT_SOURCE = PATH_USER.resolve(Paths.get("script", "src", "main", "java"));

	public static final Image ICON_16 = readImage("icon16.png");
	public static final Image ICON_22 = readImage("icon22.png");
	public static final Image ICON_32 = readImage("icon32.png");

	public static final List<Image> ICONS = new ArrayList<>();

	public static final Random RANDOM = new BobRand();

	// The FastRSC launcher's login key, launcher/src/main/resources/fastrsc/launcher/login-rsa.pub.pem: APOS logs in to
	// the launcher on this machine, which ends the login with its private half.
	public static final String RSA_MODULUS = "8751401790854725351001470188831540538410362094769245597037872687365983848672025048218817923800364260182036419264357713741515863504822797758133597814906961";
	public static final String RSA_EXPONENT = "65537";

	public static final int OP_NPC_ATTACK = 190;
	public static final int OP_NPC_ACTION = 202;
	public static final int OP_NPC_TALK = 153;
	public static final int OP_NPC_USEWITH = 135;
	public static final int OP_NPC_CAST = 50;

	public static final int OP_PLAYER_CAST = 229;
	public static final int OP_PLAYER_ATTACK = 171;
	public static final int OP_PLAYER_TRADE = 142;
	public static final int OP_PLAYER_FOLLOW = 165;
	public static final int OP_PLAYER_USEWITH = 113;

	public static final int OP_INV_ACTION = 90;
	public static final int OP_INV_DROP = 246;
	public static final int OP_INV_EQUIP = 169;
	public static final int OP_INV_UNEQUIP = 170;
	public static final int OP_INV_USEWITH = 91;
	public static final int OP_INV_CAST = 4;

	public static final int OP_GITEM_TAKE = 247;
	public static final int OP_GITEM_USEWITH = 53;
	public static final int OP_GITEM_CAST = 249;

	public static final int OP_OBJECT_USEWITH = 115;
	public static final int OP_OBJECT_ACTION1 = 136;
	public static final int OP_OBJECT_ACTION2 = 79;

	public static final int OP_BOUND_USEWITH = 161;
	public static final int OP_BOUND_ACTION1 = 14;
	public static final int OP_BOUND_ACTION2 = 127;

	public static final int OP_BANK_DEPOSIT = 23;
	public static final int OP_BANK_WITHDRAW = 22;
	public static final int OP_BANK_CLOSE = 212;

	public static final int OP_TRADE_ACCEPT = 55;
	public static final int OP_TRADE_CONFIRM = 104;
	public static final int OP_TRADE_DECLINE = 230;

	public static final int OP_SHOP_BUY = 236;
	public static final int OP_SHOP_SELL = 221;
	public static final int OP_SHOP_CLOSE = 166;

	public static final int OP_PRAYER_ENABLE = 60;
	public static final int OP_PRAYER_DISABLE = 254;

	public static final int OP_SELF_CAST = 137;
	public static final int OP_DIALOG_ANSWER = 116;
	public static final int OP_SET_COMBAT_STYLE = 29;
	public static final int OP_LOGOUT = 102;

	public static final Font UI_FONT = getUIFont();

	public static final String DEFAULT_JAR = "rsclassic.jar";

	static {
		ICONS.add(ICON_16);
		ICONS.add(ICON_22);
		ICONS.add(ICON_32);
	}

	private Constants() {
	}

	/** bot.jar's folder, or the working directory when the classes are not in a jar. */
	private static Path install() {
		try {
			final Path code = Paths.get(Constants.class.getProtectionDomain().getCodeSource().getLocation().toURI());
			if (code.toString().endsWith(".jar")) {
				return code.toAbsolutePath().getParent();
			}
		} catch (final Exception ignored) {
		}
		return Paths.get("");
	}

	private static Image readImage(final String image) {
		try {
			return ImageIO.read(PATH_ICON.resolve(image).toFile());
		} catch (final Throwable t) {
			System.out.println("Error loading icon: " + t);
		}
		return null;
	}

	private static Font getUIFont() {
		final Font _default = new Canvas().getFont();
		int style = Font.PLAIN;
		int size = 12;
		if (_default != null) {
			style = _default.getStyle();
			size = _default.getSize();
		}
		final Properties p = BotLoader.getProperties();
		String name = null;
		if (p != null) {
			name = p.getProperty("font");
		}
		if (name == null || name.isEmpty()) {
			name = Font.SANS_SERIF;
		}
		return new Font(name, style, size);
	}
}
