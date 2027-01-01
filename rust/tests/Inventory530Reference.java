/* Text-only port of Decoders530.ITEM_ACTION_1..5 and IoBuffer at 88f3482.
 * Uses independent Java byte operations. No client, media or session is loaded.
 */
import java.io.ByteArrayOutputStream;
import java.util.HexFormat;
public final class Inventory530Reference {
    static final class Buffer {
        final ByteArrayOutputStream out = new ByteArrayOutputStream();
        void p1(int v) { out.write(v); }
        void p2(int v) { p1(v >>> 8); p1(v); }
        void p2A(int v) { p1(v >>> 8); p1(v + 128); }
        void p2le(int v) { p1(v); p1(v >>> 8); }
        void p2leA(int v) { p1(v + 128); p1(v >>> 8); }
        void p4le(int v) { p1(v); p1(v >>> 8); p1(v >>> 16); p1(v >>> 24); }
        void p4A(int v) { p1(v >>> 8); p1(v); p1(v >>> 24); p1(v >>> 16); }
        void p4B(int v) { p1(v >>> 16); p1(v >>> 24); p1(v); p1(v >>> 8); }
    }
    static void emit(String name, int slot, int id, int hash) {
        int[] ops = {156, 55, 153, 161, 135};
        for (int i = 0; i < 5; i++) {
            Buffer b = new Buffer();
            switch (i) {
                case 0 -> { b.p2leA(slot); b.p2A(id); b.p4le(hash); }
                case 1 -> { b.p2le(id); b.p2A(slot); b.p4A(hash); }
                case 2 -> { b.p4le(hash); b.p2le(slot); b.p2le(id); }
                case 3 -> { b.p4le(hash); b.p2leA(id); b.p2leA(slot); }
                case 4 -> { b.p2A(id); b.p2A(slot); b.p4B(hash); }
            }
            System.out.println(name + " " + ops[i] + " " + HexFormat.of().formatHex(b.out.toByteArray()));
        }
    }
    public static void main(String[] args) {
        emit("mixed", 0x1234, 0x9abc, 0x11223344);
        emit("sword", 0, 1277, 149 << 16);
        emit("boundaries", 65535, 65535, -1);
        emit("zero", 0, 0, 0);
    }
}
