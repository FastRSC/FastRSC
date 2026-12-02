package orsc.multiclient;

import com.openrsc.client.model.Sprite;

import java.io.BufferedInputStream;
import java.io.BufferedReader;
import java.io.ByteArrayInputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.OutputStreamWriter;
import java.net.URL;
import java.util.zip.GZIPInputStream;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;

import orsc.Config;
import orsc.buffers.RSBuffer_Bits;
import orsc.mudclient;
import orsc.util.GenUtil;

public interface ClientPort {

	boolean drawLoading(int i);

	void showLoadingProgress(int percentage, String status);

	void initListeners();

	void crashed();

	void drawLoadingError();

	void drawOutOfMemoryError();

	boolean isDisplayable();

	void drawTextBox(String line2, byte var2, String line1);

	void initGraphics();

	void draw();

	void close();

	String getCacheLocation();

	Sprite getBattery(int level);

	int getBatteryPercent();

	boolean getBatteryCharging();

	Sprite getConnectivity(int level);

	String getConnectivityText();

	void resized();

	Sprite getSpriteFromByteArray(ByteArrayInputStream byteArrayInputStream);

	void playSound(byte[] soundData, int offset, int dataLength);

	void stopSoundPlayer();

	void drawKeyboard();

	void closeKeyboard();

	void setTitle(String title);

	void setIconImage(String serverName);

	/*
	 * Platform hooks: what a platform without the desktop's file system does in their place. The defaults are what the
	 * desktop and Android clients do; the browser client (fastrsc's clients/java/browser) overrides them.
	 */

	/** A cache file's bytes, by the path the client built for it. */
	default InputStream openCacheFile(String path) throws IOException {
		return new BufferedInputStream(new FileInputStream(path));
	}

	/** A cache file's bytes. */
	default InputStream openCacheFile(File file) throws IOException {
		return new FileInputStream(file);
	}

	default boolean cacheFileExists(File file) {
		return file.exists();
	}

	/** A cache archive (models, the library) already unpacked, or null to read and unpack it from the cache file. */
	default byte[] unpackedArchive(String filename) {
		return null;
	}

	/** A cache archive (the sprites, the landscapes): a zip file on the desktop. */
	interface CacheArchive {
		ZipEntry getEntry(String name);

		InputStream getInputStream(ZipEntry entry) throws IOException;
	}

	default CacheArchive openCacheArchive(File file) throws IOException {
		ZipFile zip = new ZipFile(file);
		return new CacheArchive() {
			@Override
			public ZipEntry getEntry(String name) {
				return zip.getEntry(name);
			}

			@Override
			public InputStream getInputStream(ZipEntry entry) throws IOException {
				return zip.getInputStream(entry);
			}
		};
	}

	/** A gzipped cache file's bytes, inflated. */
	default InputStream openGzippedCacheFile(File file) throws IOException {
		return new GZIPInputStream(new FileInputStream(file));
	}

	/** Whether the client lists the cache's sound files and unpacks sounds.mem as it loads. */
	default boolean preloadsSounds() {
		return true;
	}

	/** The hash of the landscape archive the client reports at login. */
	default String landscapeHash(String path) throws Exception {
		return GenUtil.getMD5Checksum(path);
	}

	/** The URL the client's classes were loaded from, which names the jar when it runs from one. */
	default String getCodeLocation() {
		URL location = mudclient.class.getResource("/" + mudclient.class.getName().replace('.', '/') + ".class");
		return location != null ? location.toString() : "unknown";
	}

	/**
	 * Asks for a fresh login (a username and a one-time token), answered later through
	 * {@link orsc.mudclient#loginAnswered}; false when there is no one to ask. Only the browser client has.
	 */
	default boolean requestLogin() {
		return false;
	}

	/** Handles a packet of the platform's own, before the client's packets; false when the opcode is not one. */
	default boolean handlePlatformPacket(int opcode, RSBuffer_Bits packet) {
		return false;
	}

	static boolean saveHideIp(int preference) {
		FileOutputStream fileout;
		try {
			fileout = new FileOutputStream(Config.F_CACHE_DIR + File.separator + "hideIp.txt");

			OutputStreamWriter outputWriter = new OutputStreamWriter(fileout);
			outputWriter.write("" + preference);
			outputWriter.close();
			return true;
		} catch (Exception ignored) {
		}
		return false;
	}

	static int loadHideIp() {
		try {
			FileInputStream in = new FileInputStream(Config.F_CACHE_DIR + File.separator + "hideIp.txt");
			InputStreamReader inputStreamReader = new InputStreamReader(in);
			BufferedReader bufferedReader = new BufferedReader(inputStreamReader);
			StringBuilder sb = new StringBuilder();
			String line;
			while ((line = bufferedReader.readLine()) != null) {
				sb.append(line);
			}
			in.close();

			return Integer.parseInt(sb.toString());
		} catch (Exception ignored) {
		}
		return 0;
	}

	static boolean saveCredentials(String creds) {
		FileOutputStream fileout;
		try {
			fileout = new FileOutputStream(Config.F_CACHE_DIR + File.separator + "credentials.txt");

			OutputStreamWriter outputWriter = new OutputStreamWriter(fileout);
			outputWriter.write(creds);
			outputWriter.close();
			return true;
		} catch (Exception ignored) {
		}
		return false;
	}

	static String loadCredentials() {
		try {
			FileInputStream in = new FileInputStream(Config.F_CACHE_DIR + File.separator + "credentials.txt");
			InputStreamReader inputStreamReader = new InputStreamReader(in);
			BufferedReader bufferedReader = new BufferedReader(inputStreamReader);
			StringBuilder sb = new StringBuilder();
			String line;
			while ((line = bufferedReader.readLine()) != null) {
				sb.append(line);
			}
			in.close();

			return sb.toString();
		} catch (Exception ignored) {
		}
		return "";
	}

	static String loadIP() {
		if (orsc.LauncherLogin.active()) {
			return orsc.LauncherLogin.host();
		}
		try {
			FileInputStream in = new FileInputStream(Config.F_CACHE_DIR + File.separator + "ip.txt");
			InputStreamReader inputStreamReader = new InputStreamReader(in);
			BufferedReader bufferedReader = new BufferedReader(inputStreamReader);
			StringBuilder sb = new StringBuilder();
			String line;
			while ((line = bufferedReader.readLine()) != null) {
				sb.append(line);
			}
			in.close();

			return sb.toString();
		} catch (Exception ignored) {
		}
		return "";
	}

	static int loadPort() {
		if (orsc.LauncherLogin.active()) {
			return orsc.LauncherLogin.port();
		}
		try {
			FileInputStream in = new FileInputStream(Config.F_CACHE_DIR + File.separator + "port.txt");
			InputStreamReader inputStreamReader = new InputStreamReader(in);
			BufferedReader bufferedReader = new BufferedReader(inputStreamReader);
			StringBuilder sb = new StringBuilder();
			String line;
			while ((line = bufferedReader.readLine()) != null) {
				sb.append(line);
			}
			in.close();

			return Integer.parseInt(sb.toString());
		} catch (Exception ignored) {
		}
		return 0;
	}
}
