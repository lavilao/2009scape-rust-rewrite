/* Source-only fixtures for NpcType.decode at upstream 88f3482.
 * Encodes only definition metadata. No cache or model archives are opened.
 */
import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.util.HexFormat;
public final class NpcDefinition530Reference {
    static final class Buffer extends ByteArrayOutputStream {
        void p1(int n) { write(n); }
        void p2(int n) { p1(n >>> 8); p1(n); }
        void p3(int n) { p1(n >>> 16); p2(n); }
        void p4(int n) { p2(n >>> 16); p2(n); }
        void string(String value) { writeBytes(value.getBytes(StandardCharsets.US_ASCII)); p1(0); }
    }
    static void emit(String name, int... prefix) {
        Buffer b = new Buffer();
        for (int n : prefix) b.p1(n);
        finish(name, b);
    }
    static void finish(String name, Buffer b) {
        b.p1(2); b.string("Aligned");
        b.p1(95); b.p2(321);
        b.p1(1); b.p1(1); b.p2(0x1234);
        b.p1(0);
        System.out.println(name + " " + HexFormat.of().formatHex(b.toByteArray()));
    }
    public static void main(String[] args) {
        emit("ignored-unknown-opcodes", 138, 255, 255, 159, 165, 255);
        emit("headicon", 102, 0x12, 0x34);
        emit("rotation", 103, 0x12, 0x34);
        emit("two-bytes-115", 115, 0x12, 0x34);
        emit("rotation-flag", 109);
        emit("shadow-flag", 111);
        emit("minimap-marker", 126, 0x12, 0x34);
        emit("morph-106", 106, 255, 255, 0x12, 0x34, 1, 0, 42, 255, 255);
        emit("morph-118", 118, 255, 255, 0x12, 0x34, 0, 99, 1, 0, 42, 255, 255);
        emit("recolors", 40, 2, 0x12, 0x34, 0x56, 0x78, 0xff, 0xfe, 0, 0x22);
        Buffer params = new Buffer();
        params.p1(249); params.p1(2);
        params.p1(1); params.p3(0x123400); params.string("fixture");
        params.p1(0); params.p3(0x567801); params.p4(0x12345678);
        finish("params", params);
        Buffer options = new Buffer();
        options.p1(30); options.string("Talk-to");
        options.p1(31); options.string("Attack");
        options.p1(32); options.string("Pickpocket");
        options.p1(33); options.string("Hidden");
        options.p1(34); options.string("Trade");
        finish("options", options);
    }
}
