/* Text-only reference port of Decoders530.USEWITH_ITEM at upstream 88f3482.
 * Java buffer transforms are independent of the Rust writer/reader.
 * This generates field-order fixtures, without any client, cache or session.
 */
import java.io.ByteArrayOutputStream;
import java.util.HexFormat;
public final class ItemUse530Reference {
    static final class Buffer {
        final ByteArrayOutputStream out = new ByteArrayOutputStream();
        void p1(int value) { out.write(value); }
        void p2(int value) { p1(value >>> 8); p1(value); }
        void p2le(int value) { p1(value); p1(value >>> 8); }
        void p2leA(int value) { p1(value + 128); p1(value >>> 8); }
        void p4le(int value) { p1(value); p1(value >>> 8); p1(value >>> 16); p1(value >>> 24); }
    }
    static void emit(String name, int usedSlot, int usedHash, int targetSlot, int targetHash, int usedId, int targetId) {
        Buffer b = new Buffer();
        b.p2(usedSlot); b.p4le(usedHash); b.p2le(targetSlot); b.p4le(targetHash);
        b.p2leA(usedId); b.p2leA(targetId);
        System.out.println(name + " " + HexFormat.of().formatHex(b.out.toByteArray()));
    }
    public static void main(String[] args) {
        emit("mixed", 0x1234,0x11223344,0x5678,0x55667788,0x9abc,0xdef0);
        emit("vinegar", 0,149 << 16,1,149 << 16,7810,1931);
        emit("boundaries", 65535,-1,0,0,65535,0);
    }
}
