package fastrsc.applet;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Map;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;
import java.util.zip.ZipOutputStream;
import org.objectweb.asm.ClassReader;
import org.objectweb.asm.ClassWriter;
import org.objectweb.asm.Opcodes;
import org.objectweb.asm.commons.ClassRemapper;
import org.objectweb.asm.commons.SimpleRemapper;
import org.objectweb.asm.tree.AbstractInsnNode;
import org.objectweb.asm.tree.ClassNode;
import org.objectweb.asm.tree.FieldInsnNode;
import org.objectweb.asm.tree.IincInsnNode;
import org.objectweb.asm.tree.InsnList;
import org.objectweb.asm.tree.InsnNode;
import org.objectweb.asm.tree.LdcInsnNode;
import org.objectweb.asm.tree.IntInsnNode;
import org.objectweb.asm.tree.MethodInsnNode;
import org.objectweb.asm.tree.MethodNode;
import org.objectweb.asm.tree.TypeInsnNode;
import org.objectweb.asm.tree.VarInsnNode;

/**
 * A jar's classes with every reference to {@code java.applet} turned to {@code fastrsc.applet} ({@link Applet}), its
 * other entries as they are: {@code RemapApplet <in.jar> <out.jar>}. The names alone change, so the code does what it
 * did; a class that never named {@code java.applet} is copied byte for byte.
 *
 * <p>Jagex's game class ({@code client}) loses its login screen's password box ({@link #loginScreen}): OK, or Enter in
 * the username box, logs in with the account's password, {@code LoginWorlds.password()} (APOS's); the login panel, once
 * drawn, calls {@code LoginWorlds.drawHook()}, which draws the Worlds button's list over it; and its game connection,
 * {@code new Socket(InetAddress, int)}, is {@code LoginWorlds.socket} ({@link #gameSocket}), which asks for the world
 * chosen on it. Its lost connection reads its logout timeout through {@code LoginListener.lostConnectionLogoutTimeout}
 * ({@link #lostConnection}), so a session the launcher's Play logged in goes to the login screen rather than logging in
 * again.
 */
public final class RemapApplet {

    private static final SimpleRemapper REMAP = new SimpleRemapper(Map.of(
            "java/applet/Applet", "fastrsc/applet/Applet",
            "java/applet/AppletStub", "fastrsc/applet/AppletStub",
            "java/applet/AppletContext", "fastrsc/applet/AppletContext",
            "java/applet/AudioClip", "fastrsc/applet/AudioClip"));

    private RemapApplet() {}

    public static void main(String[] args) throws IOException {
        Path in = Path.of(args[0]);
        Path out = Path.of(args[1]);
        Files.createDirectories(out.toAbsolutePath().getParent());
        int changed = 0;
        try (ZipFile zip = new ZipFile(in.toFile()); OutputStream o = Files.newOutputStream(out);
                ZipOutputStream z = new ZipOutputStream(o)) {
            for (ZipEntry e : java.util.Collections.list(zip.entries())) {
                byte[] bytes;
                try (InputStream s = zip.getInputStream(e)) {
                    bytes = s.readAllBytes();
                }
                if (e.getName().endsWith(".class") && contains(bytes, "java/applet/")) {
                    ClassReader r = new ClassReader(bytes);
                    ClassWriter w = new ClassWriter(0);
                    r.accept(new ClassRemapper(w, REMAP), 0);
                    bytes = w.toByteArray();
                    changed++;
                }
                if (e.getName().equals(GAME_CLASS + ".class")) {
                    bytes = lostConnection(loginScreen(gameSocket(bytes)));
                }
                ZipEntry copy = new ZipEntry(e.getName());
                copy.setTime(e.getTime());
                z.putNextEntry(copy);
                z.write(bytes);
                z.closeEntry();
            }
        }
        System.out.println(in.getFileName() + ": " + changed + " classes off java.applet");
    }

    private static final String GAME_CLASS = "client";

    /** {@code bytes}, a class, with its {@code new Socket(InetAddress, int)} calls made {@code LoginWorlds.socket}. */
    static byte[] gameSocket(byte[] bytes) {
        ClassNode c = new ClassNode();
        new ClassReader(bytes).accept(c, 0);
        int rewritten = 0;
        for (MethodNode m : c.methods) {
            for (AbstractInsnNode i = m.instructions.getFirst(); i != null; i = i.getNext()) {
                if (i.getOpcode() != Opcodes.NEW || !((TypeInsnNode) i).desc.equals("java/net/Socket")
                        || i.getNext() == null || i.getNext().getOpcode() != Opcodes.DUP) {
                    continue;
                }
                // The arguments between the new and its constructor push and pop only their own values.
                AbstractInsnNode init = i.getNext().getNext();
                while (init != null && !(init.getOpcode() == Opcodes.INVOKESPECIAL
                        && ((MethodInsnNode) init).owner.equals("java/net/Socket") && ((MethodInsnNode) init).name.equals("<init>"))) {
                    init = init.getNext();
                }
                if (init == null || !((MethodInsnNode) init).desc.equals("(Ljava/net/InetAddress;I)V")) {
                    continue;
                }
                AbstractInsnNode next = i.getNext().getNext();
                m.instructions.remove(i.getNext());
                m.instructions.remove(i);
                m.instructions.set(init, new MethodInsnNode(Opcodes.INVOKESTATIC, "LoginWorlds", "socket",
                        "(Ljava/net/InetAddress;I)Ljava/net/Socket;", false));
                rewritten++;
                i = next;
            }
        }
        if (rewritten == 0) {
            throw new IllegalStateException(GAME_CLASS + " opens no new Socket(InetAddress, int)");
        }
        ClassWriter w = new ClassWriter(0);
        c.accept(w);
        System.out.println(GAME_CLASS + ": " + rewritten + " game sockets opened by LoginWorlds.socket");
        return w.toByteArray();
    }

    /** The string table's index of the login screen's "Password:" label. */
    private static final int PASSWORD_LABEL = 234;

    /**
     * {@code bytes}, the game class, its login panel without the password row: the label, its box and its text field go,
     * and the field's index names the username's field instead. Enter in the username box no longer moves to the
     * password's, so it reaches the login check, which then sends {@code LoginWorlds.password()} for the password. The
     * username's control is handed to {@code LoginWorlds.usernameControl(int)}, and the screen's reset for its showing (the
     * box emptied) is preceded by {@code LoginWorlds.loginShowing()}, which notes the box's text, and followed by
     * {@code LoginWorlds.loginShown()}, which fills it the first time and puts the noted text back after. The
     * login panel's draw (its field, a byte, the panel's {@code (B)V} method) is followed by {@code LoginWorlds.drawHook()}.
     */
    static byte[] loginScreen(byte[] bytes) {
        ClassNode c = new ClassNode();
        new ClassReader(bytes).accept(c, 0);
        FieldInsnNode username = null;
        FieldInsnNode password = null;
        FieldInsnNode panel = null;
        for (MethodNode m : c.methods) {
            for (AbstractInsnNode i = m.instructions.getFirst(); i != null; i = i.getNext()) {
                if (!(i instanceof FieldInsnNode f && f.getOpcode() == Opcodes.GETSTATIC && f.owner.equals(GAME_CLASS)
                        && f.desc.equals("[Ljava/lang/String;") && i.getNext() instanceof IntInsnNode n
                        && n.operand == PASSWORD_LABEL)) {
                    continue;
                }
                AbstractInsnNode row = i;
                while (row != null && !(row instanceof IincInsnNode)) {
                    row = row.getPrevious();
                }
                AbstractInsnNode field = i;
                while (field != null && field.getOpcode() != Opcodes.PUTFIELD) {
                    field = field.getNext();
                }
                AbstractInsnNode previous = row == null ? null : row.getPrevious();
                while (previous != null && previous.getOpcode() != Opcodes.PUTFIELD) {
                    previous = previous.getPrevious();
                }
                if (field == null || previous == null || password != null) {
                    throw new IllegalStateException(GAME_CLASS + "'s login panel is not as expected");
                }
                password = (FieldInsnNode) field;
                username = (FieldInsnNode) previous;
                for (AbstractInsnNode p = i; p != null && panel == null; p = p.getPrevious()) {
                    if (p instanceof FieldInsnNode put && put.getOpcode() == Opcodes.PUTFIELD && put.desc.startsWith("L")) {
                        panel = put;
                    }
                }
                for (AbstractInsnNode r = row.getNext(); r != field; ) {
                    AbstractInsnNode next = r.getNext();
                    if (r.getOpcode() >= 0) {
                        m.instructions.remove(r);
                    }
                    r = next;
                }
                InsnList alias = new InsnList();
                alias.add(new VarInsnNode(Opcodes.ALOAD, 0));
                alias.add(new VarInsnNode(Opcodes.ALOAD, 0));
                alias.add(new FieldInsnNode(Opcodes.GETFIELD, GAME_CLASS, username.name, username.desc));
                m.instructions.insertBefore(field, alias);
                InsnList hand = new InsnList();
                hand.add(new VarInsnNode(Opcodes.ALOAD, 0));
                hand.add(new FieldInsnNode(Opcodes.GETFIELD, GAME_CLASS, username.name, username.desc));
                hand.add(new MethodInsnNode(Opcodes.INVOKESTATIC, "LoginWorlds", "usernameControl", "(I)V", false));
                m.instructions.insert(field, hand);
                break;
            }
        }
        if (password == null || panel == null) {
            throw new IllegalStateException(GAME_CLASS + " has no login panel");
        }
        int shown = 0;
        for (MethodNode m : c.methods) {
            for (AbstractInsnNode i = m.instructions.getFirst(); i != null; i = i.getNext()) {
                if (isField(i, password) && i.getNext() instanceof LdcInsnNode l && "".equals(l.cst)) {
                    AbstractInsnNode set = i.getNext();
                    while (set != null && !(set instanceof MethodInsnNode)) {
                        set = set.getNext();
                    }
                    if (set == null) {
                        throw new IllegalStateException(GAME_CLASS + "'s login screen is not reset as expected");
                    }
                    m.instructions.insert(set, new MethodInsnNode(Opcodes.INVOKESTATIC, "LoginWorlds", "loginShown", "()V",
                            false));
                    m.instructions.insert(new MethodInsnNode(Opcodes.INVOKESTATIC, "LoginWorlds", "loginShowing", "()V",
                            false));
                    shown++;
                    i = set;
                }
            }
        }
        if (shown != 1) {
            throw new IllegalStateException(GAME_CLASS + "'s login screen is reset " + shown + " times, not once");
        }
        int enter = 0;
        int typed = 0;
        for (MethodNode m : c.methods) {
            for (AbstractInsnNode i = m.instructions.getFirst(); i != null; i = i.getNext()) {
                if (!(i instanceof MethodInsnNode call) || call.getOpcode() != Opcodes.INVOKEVIRTUAL) {
                    continue;
                }
                AbstractInsnNode arg = call.getPrevious();
                if (call.desc.equals("(BI)Z") && isField(arg, username) && isField(m, password)) {
                    // Enter in the username box, which moved to the password's: read here, it would be consumed
                    // before the login check, which reads it from the same field.
                    InsnList none = new InsnList();
                    none.add(new InsnNode(Opcodes.POP2));
                    none.add(new InsnNode(Opcodes.POP));
                    none.add(new InsnNode(Opcodes.ICONST_0));
                    AbstractInsnNode last = none.getLast();
                    m.instructions.insert(call, none);
                    m.instructions.remove(call);
                    i = last;
                    enter++;
                } else if (call.desc.equals("(II)Ljava/lang/String;") && arg != null && isField(arg.getPrevious(), password)) {
                    InsnList token = new InsnList();
                    token.add(new InsnNode(Opcodes.POP));
                    token.add(new MethodInsnNode(Opcodes.INVOKESTATIC, "LoginWorlds", "password", "()Ljava/lang/String;",
                            false));
                    AbstractInsnNode last = token.getLast();
                    m.instructions.insert(call, token);
                    i = last;
                    typed++;
                }
            }
        }
        if (enter != 1 || typed != 1) {
            throw new IllegalStateException(GAME_CLASS + "'s login reads its fields " + enter + " and " + typed + " times, not once");
        }
        int drawn = 0;
        String panelClass = panel.desc.substring(1, panel.desc.length() - 1);
        for (MethodNode m : c.methods) {
            for (AbstractInsnNode i = m.instructions.getFirst(); i != null; i = i.getNext()) {
                if (i.getOpcode() == Opcodes.GETFIELD && isField(i, panel) && i.getNext() instanceof IntInsnNode
                        && i.getNext().getNext() instanceof MethodInsnNode d && d.getOpcode() == Opcodes.INVOKEVIRTUAL
                        && d.owner.equals(panelClass) && d.desc.equals("(B)V")) {
                    m.instructions.insert(d, new MethodInsnNode(Opcodes.INVOKESTATIC, "LoginWorlds", "drawHook", "()V", false));
                    drawn++;
                }
            }
        }
        if (drawn != 1) {
            throw new IllegalStateException(GAME_CLASS + "'s login panel is drawn " + drawn + " times, not once");
        }
        ClassWriter w = new ClassWriter(0);
        c.accept(w);
        System.out.println(GAME_CLASS + ": the login screen's password box removed, its Worlds list drawn");
        return w.toByteArray();
    }

    /**
     * {@code bytes}, the game class, its lost connection's read of the logout timeout passed through {@code
     * LoginListener.lostConnectionLogoutTimeout(int)}: the method that logs in again with the reconnect flag ({@code
     * a(-12, password, username, true)}) unless that timeout is set, when it goes to the login screen. A value replaced in
     * line, so no branch or frame is added.
     */
    static byte[] lostConnection(byte[] bytes) {
        ClassNode c = new ClassNode();
        new ClassReader(bytes).accept(c, 0);
        int patched = 0;
        for (MethodNode m : c.methods) {
            if (!m.desc.equals("(I)V") || !reconnects(m)) {
                continue;
            }
            AbstractInsnNode read = m.instructions.getFirst();
            while (read != null && !(read.getOpcode() == Opcodes.GETFIELD && ((FieldInsnNode) read).owner.equals(GAME_CLASS)
                    && ((FieldInsnNode) read).desc.equals("I"))) {
                read = read.getNext();
            }
            AbstractInsnNode branch = read;
            while (branch != null && !(branch instanceof org.objectweb.asm.tree.JumpInsnNode)) {
                branch = branch.getNext();
            }
            if (read == null || branch == null || branch.getOpcode() != Opcodes.IF_ICMPEQ) {
                throw new IllegalStateException(GAME_CLASS + "'s lost connection is not as expected");
            }
            m.instructions.insert(read, new MethodInsnNode(Opcodes.INVOKESTATIC, "LoginListener", "lostConnectionLogoutTimeout",
                    "(I)I", false));
            patched++;
        }
        if (patched != 1) {
            throw new IllegalStateException(GAME_CLASS + " has " + patched + " lost connections, not one");
        }
        ClassWriter w = new ClassWriter(0);
        c.accept(w);
        System.out.println(GAME_CLASS + ": a lost connection of a launched session goes to the login screen");
        return w.toByteArray();
    }

    /** Whether {@code m} logs in with the reconnect flag: {@code a(int, String, String, true)} on the game class. */
    private static boolean reconnects(MethodNode m) {
        for (AbstractInsnNode i = m.instructions.getFirst(); i != null; i = i.getNext()) {
            if (i instanceof MethodInsnNode call && call.owner.equals(GAME_CLASS)
                    && call.desc.equals("(ILjava/lang/String;Ljava/lang/String;Z)V") && call.getPrevious() != null
                    && call.getPrevious().getOpcode() == Opcodes.ICONST_1) {
                return true;
            }
        }
        return false;
    }

    private static boolean isField(AbstractInsnNode i, FieldInsnNode field) {
        return i instanceof FieldInsnNode f && f.getOpcode() == Opcodes.GETFIELD && f.owner.equals(field.owner)
                && f.name.equals(field.name) && f.desc.equals(field.desc);
    }

    private static boolean isField(MethodNode m, FieldInsnNode field) {
        for (AbstractInsnNode i = m.instructions.getFirst(); i != null; i = i.getNext()) {
            if (isField(i, field)) {
                return true;
            }
        }
        return false;
    }

    private static boolean contains(byte[] bytes, String s) {
        byte[] n = s.getBytes(java.nio.charset.StandardCharsets.US_ASCII);
        outer:
        for (int i = 0; i + n.length <= bytes.length; i++) {
            for (int j = 0; j < n.length; j++) {
                if (bytes[i + j] != n[j]) {
                    continue outer;
                }
            }
            return true;
        }
        return false;
    }
}
