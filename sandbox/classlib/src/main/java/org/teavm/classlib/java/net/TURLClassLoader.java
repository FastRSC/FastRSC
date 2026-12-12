// Added for fastrsc's WebAssembly world: the part of the JDK API fastrsc calls.
// It loads no classes: it names the directories ResourceBundle.getBundle reads properties from.
package org.teavm.classlib.java.net;

public class TURLClassLoader extends org.teavm.classlib.java.lang.TClassLoader {
    private final java.util.List<String> dirs = new java.util.ArrayList<>();

    public TURLClassLoader(TURL[] urls) {
        for (TURL u : urls) {
            if (u.getProtocol().equals("file")) {
                // TeaVM's Path.toUri writes file://data/x for /data/x, so the URL's host is the path's first name.
                String host = u.getHost();
                dirs.add(host == null || host.isEmpty() ? u.getFile() : "/" + host + u.getFile());
            }
        }
    }

    public java.util.List<String> directories() {
        return dirs;
    }
}
