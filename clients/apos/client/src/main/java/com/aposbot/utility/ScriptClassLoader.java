package com.aposbot.utility;

import com.aposbot.Constants;

import java.net.MalformedURLException;
import java.net.URL;
import java.net.URLClassLoader;

/**
 * The user's own scripts first, those compiled from their sources ({@link UserScripts}) then those they compiled, then
 * those installed; made for each script started, so an edit takes at the next.
 */
public final class ScriptClassLoader extends URLClassLoader {
	public ScriptClassLoader() throws MalformedURLException {
		super(urls());
	}

	private static URL[] urls() throws MalformedURLException {
		final java.nio.file.Path compiled = UserScripts.compiled();
		final java.util.List<URL> urls = new java.util.ArrayList<>();
		if (compiled != null) {
			urls.add(compiled.toUri().toURL());
		}
		urls.add(Constants.PATH_SCRIPT.toUri().toURL());
		urls.add(Constants.PATH_SCRIPT_INSTALLED.toUri().toURL());
		return urls.toArray(new URL[0]);
	}
}
