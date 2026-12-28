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

    static void client(int port, RSAPublicKey key) throws Exception {
        try (Socket socket = new Socket("127.0.0.1", port)) {
            socket.setSoTimeout(TIMEOUT);
            var in = new DataInputStream(socket.getInputStream());
            var out = new DataOutputStream(socket.getOutputStream());
            out.write(new byte[]{14, (byte)((NAME >> 16) & 31)});
            check(in.readUnsignedByte() == 0, "seed status");
            long seed = in.readLong();
            byte[] plain = ByteBuffer.allocate(29 + PASSWORD.length).put((byte)10)
                .putLong(1234).putLong(seed).putLong(NAME).put(PASSWORD).putInt(0).array();
            byte[] cipher = encrypted(key, plain);
            out.writeByte(16);
            out.writeShort(165 + cipher.length);
            out.writeInt(530);
            out.writeInt(0xff000101);
            out.writeShort(765);
            out.writeShort(503);
            out.write(new byte[152]); // AA, UID, settings, affiliate, prefs, counter and 29 CRCs
            out.writeByte(cipher.length);
            out.write(cipher);
            check(in.readUnsignedByte() == 2, "login");
            check(in.readNBytes(11).length == 11, "login header");
            check(in.readUnsignedByte() == 162, "initial scene");
            var region = ByteBuffer.wrap(in.readNBytes(in.readUnsignedShort()));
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
                int length = switch (op) {
                    case 32, 105, 162, 225 -> in.readUnsignedShort();
                    case 70 -> in.readUnsignedByte();
                    case 145 -> 5;
                    case 155 -> 9;
                    case 234 -> 1;
                    case 38 -> 6;
                    default -> throw new IOException("unexpected opcode " + op);
                };
                var b = ByteBuffer.wrap(in.readNBytes(length));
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
                var block = ByteBuffer.wrap(in.readNBytes(in.readUnsignedShort()));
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
                check(Arrays.equals(in.readNBytes(WALK.length), WALK), "walk");
                out.write(new byte[]{105,0,11,0,(byte)149,0,0,0,93,0,1,127,5,72});
                out.write(new byte[]{(byte)225,0,2,(byte)176,0}); // single east step
                check(Arrays.equals(in.readNBytes(LOGOUT.length), LOGOUT), "logout action");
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
        client(Integer.parseInt(args[0]), (RSAPublicKey)factory.generatePublic(new X509EncodedKeySpec(pem(publicKey))));
        server(args[3], publicKey, (RSAPrivateKey)factory.generatePrivate(new PKCS8EncodedKeySpec(pem(Path.of(args[2])))));
    }
}
