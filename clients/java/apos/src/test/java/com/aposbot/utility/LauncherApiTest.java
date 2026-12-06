package com.aposbot.utility;

import org.junit.jupiter.api.Test;

import static org.junit.jupiter.api.Assertions.assertEquals;

/**
 * {@code ::world} read as the launcher reads it (docs/launcher-tunnel.md §4.1), the read every GUI client's Worlds choice
 * takes from a command it sends: the Java client's and IdleRSC's copy of this interface is the same.
 */
class LauncherApiTest {

	@Test
	void a_world_command_names_its_world() {
		assertEquals(3, LauncherApi.worldCommand("world 3"));
		assertEquals(3, LauncherApi.worldCommand("WORLD  03 "));
		assertEquals(0, LauncherApi.worldCommand("world default"));
		assertEquals(0, LauncherApi.worldCommand("World Default"));
		assertEquals(123456789, LauncherApi.worldCommand("world 123456789"));
	}

	@Test
	void anything_else_names_none() {
		for (String c : new String[] {"world", "world ", "world 0", "world two", "world 2 3", "world -2", "world 1234567890",
			"worlds 2", " world 2", "wor ld 2", "stats", ""}) {
			assertEquals(-1, LauncherApi.worldCommand(c), c);
		}
	}
}
