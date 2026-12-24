package fastrsc.harness.replay;

import fastrsc.harness.rrec.RecordCodec;
import java.io.FileDescriptor;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.util.List;

/**
 * A child of a {@link ProcessTarget} that goes wrong in the way its first argument names: at the handshake, or as a
 * server that boots and answers until its first tick.
 */
public final class WaywardChild {

    private WaywardChild() {}

    /** {@code WaywardChild <way>} as a command, on this JVM and its class path. */
    static List<String> command(String way) {
        return List.of(java.nio.file.Path.of(System.getProperty("java.home"), "bin", "java").toString(), "-cp",
                System.getProperty("java.class.path"), WaywardChild.class.getName(), way);
    }

    public static void main(String[] argv) throws IOException, InterruptedException {
        String way = argv[0];
        InputStream in = new FileInputStream(FileDescriptor.in);
        OutputStream out = new FileOutputStream(FileDescriptor.out);
        switch (way) {
            case "prints" -> {
                out.write("Server started on port 43594\n".getBytes(StandardCharsets.UTF_8));
                out.flush();
                Thread.sleep(60_000);
                return;
            }
            case "newer" -> {
                out.write(ControlProtocol.greeting(ControlProtocol.VERSION + 8));
                out.flush();
                Thread.sleep(60_000);
                return;
            }
            case "mute" -> {
                Thread.sleep(60_000);
                return;
            }
            case "leaves" -> {
                System.err.println("no such data root");
                System.exit(4);
            }
            default -> {
                in.readNBytes(4);
                out.write(ControlProtocol.greeting(ControlProtocol.VERSION));
                out.flush();
            }
        }
        long[] hashes = new long[16];
        for (int i = 0; i < 16; i++) {
            hashes[i] = 1000 + i;
        }
        while (true) {
            byte[] frame = ControlProtocol.readFrame(in);
            if (frame == null) {
                System.exit(1);
            }
            ControlProtocol.Out ok = new ControlProtocol.Out().u8(ControlProtocol.OK);
            switch (frame[0] & 0xFF) {
                case ControlProtocol.DESCRIBE -> ok.bytes(new byte[32]).i32(0);
                case ControlProtocol.INIT -> ok.i32(0);
                case ControlProtocol.START -> {
                    if (way.equals("refuses")) {
                        ok = new ControlProtocol.Out().u8(ControlProtocol.REFUSED).string("no rules for the conf key want_custom_sprites");
                    }
                }
                case ControlProtocol.PORT -> ok.i32(1);
                case ControlProtocol.DIGEST -> ok.bytes(RecordCodec.encodeServerDigest(new RecordCodec.ServerDigest(2, 0, 0, hashes, List.of())));
                case ControlProtocol.TICK_ONCE -> {
                    switch (way) {
                        case "dies" -> {
                            System.err.println("thread 'game' panicked at src/world.rs:412: index out of bounds");
                            System.err.println();
                            Runtime.getRuntime().halt(134);
                        }
                        case "hangs" -> Thread.sleep(600_000);
                        case "half" -> {
                            out.write(new byte[] {0, 0, 0, 9, 0});
                            out.flush();
                            Runtime.getRuntime().halt(0);
                        }
                        case "status" -> ok = new ControlProtocol.Out().u8(7);
                        case "long" -> ok.bool(true).u8(0);
                        case "refuses-tick" -> ok = new ControlProtocol.Out().u8(ControlProtocol.REFUSED).string("not now");
                        case "fails" -> ok = new ControlProtocol.Out().u8(ControlProtocol.FAILED).string("the tick threw: attempt to divide by zero");
                        default -> ok.bool(true);
                    }
                }
                case ControlProtocol.CLOSE -> {
                    ok.frame(out);
                    System.exit(0);
                }
                default -> {
                }
            }
            ok.frame(out);
        }
    }
}
