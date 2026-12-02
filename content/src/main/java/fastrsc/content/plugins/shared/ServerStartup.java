package fastrsc.content.plugins.shared;

import fastrsc.content.api.plugins.triggers.StartupTrigger;

public class ServerStartup implements StartupTrigger {
	@Override
	public void onStartup() {
		// nothing to do here
	}

	@Override
	public boolean blockStartup() {
		return false;
	}
}
