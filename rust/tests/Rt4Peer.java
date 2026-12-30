// Two independent JVM peers for the loopback interoperability smoke test.
// Use ephemeral test keys only. No game assets or server installation needed.
import java.io.*;
import java.math.BigInteger;
import java.net.*;
import java.nio.ByteBuffer;
import java.nio.file.*;
import java.security.*;
import java.security.interfaces.*;
import java.security.spec.*;
import java.util.*;
import static java.nio.charset.StandardCharsets.US_ASCII;

class Rt4Peer {
    static final long NAME = base37("javatest");
    static final byte[] PASSWORD = "temporary".getBytes(US_ASCII);
    static final byte[] LOGOUT = {10, 0, (byte)182, 0, 6};
    static final byte[] WALK = {(byte)215, 5, (byte)128, 12, (byte)151, 12, 18};
    static final int TIMEOUT = 15000;

    static long base37(String name) {
        long n = 0;
        for (char ch : name.toCharArray()) n = n * 37 + ch - 'a' + 1;
        return n;
    }

    static void check(boolean ok, String message) throws IOException {
        if (!ok) throw new IOException(message);
    }

    static byte[] pem(Path file) throws IOException {
        String body = Files.readString(file).replaceAll("-----[^-]+-----", "");
        return Base64.getMimeDecoder().decode(body);
    }

    static byte[] encrypted(RSAPublicKey key, byte[] plain) {
        return new BigInteger(plain).modPow(key.getPublicExponent(), key.getModulus()).toByteArray();
    }

    static byte[] exact(DataInputStream in, int length) throws IOException {
        byte[] bytes = in.readNBytes(length);
        check(bytes.length == length, "truncated frame, expected " + length + " bytes");
        return bytes;
    }

    static Socket socket(int port) throws IOException {
        Socket socket = new Socket("127.0.0.1", port);
        socket.setSoTimeout(TIMEOUT);
        return socket;
    }

    // Layout from RT4 LoginManager.loop and Decoders530's Login decoder.
    static int login(Socket socket, RSAPublicKey key, String name, String password,
                     int revision, long seedDelta) throws Exception {
        var in = new DataInputStream(socket.getInputStream());
        var out = new DataOutputStream(socket.getOutputStream());
        long encodedName = base37(name);
        out.write(new byte[]{14, (byte)((encodedName >> 16) & 31)});
        check(in.readUnsignedByte() == 0, "seed status");
        long seed = in.readLong();
        byte[] pass = password.getBytes(US_ASCII);
        byte[] plain = ByteBuffer.allocate(29 + pass.length).put((byte)10)
            .putLong(1234).putLong(seed + seedDelta).putLong(encodedName).put(pass).putInt(0).array();
        byte[] cipher = encrypted(key, plain);
        out.writeByte(16);
        out.writeShort(165 + cipher.length);
        out.writeInt(revision);
        out.writeInt(0xff000101);
        out.writeShort(765);
        out.writeShort(503);
        out.write(new byte[152]);
        out.writeByte(cipher.length);
        out.write(cipher);
        return in.readUnsignedByte();
    }

    static byte[] frame(DataInputStream in, int op) throws IOException {
        int length = switch (op) {
            case 32, 105, 162, 225 -> in.readUnsignedShort();
            case 70 -> in.readUnsignedByte();
            case 145 -> 5;
            case 155 -> 9;
            case 234 -> 1;
            case 38 -> 6;
            default -> throw new IOException("unexpected opcode " + op);
        };
        return exact(in, length);
    }

    static void rejected(int port, RSAPublicKey key, String name, String password,
                         int revision, long seedDelta, int status) throws Exception {
        try (Socket socket = socket(port)) {
            check(login(socket, key, name, password, revision, seedDelta) == status,
                "login rejection for " + name + " expected " + status);
            check(socket.getInputStream().read() == -1, "rejected login must close");
        }
    }

    static void malformed(int port, RSAPublicKey key) throws Exception {
        rejected(port, key, "badrevision", "temporary", 529, 0, 3);
        rejected(port, key, "badseed", "temporary", 530, 1, 3);
        rejected(port, key, "bridge", "incorrect", 530, 0, 3);
        try (Socket socket = socket(port)) {
            check(login(socket, key, "badframe", "temporary", 530, 0) == 2, "malformed peer login");
            var in = new DataInputStream(socket.getInputStream());
            exact(in, 11);
            // A walk has five mandatory payload bytes. A one-byte packet must
            // terminate this session without stopping the listener.
            socket.getOutputStream().write(new byte[]{(byte)215, 1, (byte)128});
            boolean closed = false;
            for (int i = 0; i < 200; i++) {
                int op = in.read();
                if (op == -1) {
                    closed = true;
                    break;
                }
                frame(in, op);
            }
            check(closed, "malformed walk session must close");
        }
        System.out.println("RT4 rejected wrong password, revision, seed and malformed walk");
    }

    // Fixture is deliberately distinct from the default male appearance.
    // Its native save is prepared and checked by rt4.sh. This validates the
    // shared save and wire projection, independently of the designer UI.
    static byte[] bridgeAppearance() throws IOException {
        var bytes = new ByteArrayOutputStream();
        var out = new DataOutputStream(bytes);
        out.write(new byte[]{1, (byte)255, (byte)255});
        for (int kit : new int[]{0, 0, 0, 0, 314, 0, 320, 331, 302, 416, 336, 0}) {
            if (kit == 0) out.writeByte(0);
            else out.writeShort(kit);
        }
        out.write(new byte[]{20, 24, 26, 3, 7});
        out.writeShort(1);
        out.writeLong(base37("bridge"));
        out.write(new byte[]{3, 3, (byte)255, 0});
        return bytes.toByteArray();
    }

    static void sharedSave(int port, RSAPublicKey key) throws Exception {
        try (Socket socket = socket(port)) {
            check(login(socket, key, "bridge", "temporary", 530, 0) == 2, "shared save login");
            var in = new DataInputStream(socket.getInputStream());
            exact(in, 11);
            check(in.readUnsignedByte() == 162, "shared save scene");
            var region = ByteBuffer.wrap(frame(in, 162));
            // The walk from 3223 to 3224 crossed an eight-tile zone boundary.
            check(region.remaining() == 153, "shared scene size");
            int localX = region.getShort() ^ 128;
            int zoneX = region.getShort(region.limit() - 6) & 65535;
            check(zoneX == 403 && (zoneX - 6) * 8 + localX == 3225, "native/RT4 shared X");
            boolean appearance = false;
            for (int i = 0; i < 200; i++) {
                int op = in.readUnsignedByte();
                if (op == 86) {
                    check(appearance, "shared appearance missing");
                    System.out.println("Native save -> Java RT4 custom appearance passed");
                    return;
                }
                byte[] bytes = frame(in, op);
                if (op == 225 && bytes.length > 4) {
                    check(bytes[5] == 4, "appearance mask");
                    int length = ((bytes[6] & 255) - 128) & 255;
                    check(length == bytes.length - 7, "appearance mask length");
                    check(Arrays.equals(Arrays.copyOfRange(bytes, 7, bytes.length), bridgeAppearance()),
                        "shared female kits, colours, name and combat level");
                    appearance = true;
                    socket.getOutputStream().write(LOGOUT);
                }
            }
            throw new IOException("shared save logout missing");
        }
    }

    static void client(int port, RSAPublicKey key) throws Exception {
        try (Socket socket = socket(port)) {
            var in = new DataInputStream(socket.getInputStream());
            var out = new DataOutputStream(socket.getOutputStream());
            check(login(socket, key, "javatest", "temporary", 530, 0) == 2, "login");
            exact(in, 11);
            rejected(port, key, "javatest", "temporary", 530, 0, 5);
            check(in.readUnsignedByte() == 162, "initial scene");
            var region = ByteBuffer.wrap(frame(in, 162));
            check(region.remaining() == 153 && region.getShort() == (54 ^ 128), "local X");
            region.position(146);
            check(region.get() == (byte)128 && region.getShort() == 402 &&
                region.getShort() == (402 ^ 128) && region.getShort() == (50 ^ 128), "scene");
            boolean moved = false, inventory = false, player = false, hp = false;
            for (int i = 0; i < 200; i++) {
                int op = in.readUnsignedByte();
                if (op == 86) {
                    check(moved && hp && player && inventory, "walk, skill, appearance or inventory");
                    System.out.println("Java client probe -> Rust server passed");
                    return;
                }
                byte[] bytes = frame(in, op);
                int length = bytes.length;
                var b = ByteBuffer.wrap(bytes);
                if (op == 38 && b.get(5) == 3) {
                    hp = b.get(0) == (byte)138 && Integer.rotateLeft(b.getInt(1), 16) == 1154;
                }
                if (op == 105 && b.getShort(4) == 93) {
                    inventory = b.getShort(6) == 28 && b.get(8) == 127 && b.getShort(9) == 1352;
                    out.write(WALK);
                }
                if (op == 225 && length > 4) {
                    player = b.get(5) == 4 && (b.get(6) & 255) - 128 == length - 7;
                }
                if (op == 225 && length == 4) moved = ((b.getInt() >>> 11) & 127) == 55;
                if (moved && hp && player && inventory && op == 225) out.write(LOGOUT);
            }
            throw new IOException("missing logout");
        }
    }

    static void server(String client, Path publicKey, RSAPrivateKey key) throws Exception {
        try (var server = new ServerSocket(0, 1, InetAddress.getByName("127.0.0.1"))) {
            server.setSoTimeout(TIMEOUT);
            var child = new ProcessBuilder(client, "--smoke", "--username", "javatest",
                "--password", "temporary", "--rt4-public-key", publicKey.toString(),
                "--port", Integer.toString(server.getLocalPort())).inheritIO().start();
            try (Socket socket = server.accept()) {
                socket.setSoTimeout(TIMEOUT);
                var in = new DataInputStream(socket.getInputStream());
                var out = new DataOutputStream(socket.getOutputStream());
                check(in.readUnsignedByte() == 14 && in.readUnsignedByte() == ((NAME >> 16) & 31), "challenge");
                long seed = new SecureRandom().nextLong();
                out.writeByte(0);
                out.writeLong(seed);
                check(in.readUnsignedByte() == 16, "request type");
                var block = ByteBuffer.wrap(exact(in, in.readUnsignedShort()));
                check(block.getInt() == 530, "revision");
                block.position(164);
                byte[] cipher = new byte[block.get() & 255];
                block.get(cipher);
                check(!block.hasRemaining(), "login size");
                var plain = ByteBuffer.wrap(new BigInteger(cipher).modPow(key.getPrivateExponent(),key.getModulus()).toByteArray());
                check(plain.get() == 10 && plain.getLong(9) == seed && plain.getLong(17) == NAME, "login fields");
                check(Arrays.equals(Arrays.copyOfRange(plain.array(), 25, plain.limit()), Arrays.copyOf(PASSWORD, PASSWORD.length + 4)), "password and terminators");
                out.write(new byte[]{2,0,0,0,0,1,0,0,0,1,1,1});
                out.writeByte(162);
                out.writeShort(153);
                out.writeShort(54 ^ 128);
                out.write(new byte[144]);
                out.writeByte(128);
                out.writeShort(402);
                out.writeShort(402 ^ 128);
                out.writeShort(50 ^ 128);
                check(Arrays.equals(exact(in, WALK.length), WALK), "walk");
                out.write(new byte[]{105,0,11,0,(byte)149,0,0,0,93,0,1,127,5,72});
                out.write(new byte[]{(byte)225,0,2,(byte)176,0}); // single east step
                check(Arrays.equals(exact(in, LOGOUT.length), LOGOUT), "logout action");
                out.writeByte(86);
                check(child.waitFor(10, java.util.concurrent.TimeUnit.SECONDS) && child.exitValue() == 0, "client exit");
                System.out.println("Rust client -> Java server probe passed");
            } finally {
                if (child.isAlive()) child.destroyForcibly();
            }
        }
    }

    public static void main(String[] args) throws Exception {
        var factory = KeyFactory.getInstance("RSA");
        var publicKey = Path.of(args[1]);
        var key = (RSAPublicKey)factory.generatePublic(new X509EncodedKeySpec(pem(publicKey)));
        int port = Integer.parseInt(args[0]);
        malformed(port, key);
        sharedSave(port, key);
        client(port, key);
        server(args[3], publicKey, (RSAPrivateKey)factory.generatePrivate(new PKCS8EncodedKeySpec(pem(Path.of(args[2])))));
    }
}
