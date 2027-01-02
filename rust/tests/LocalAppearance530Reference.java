/* Source-only PlayerRenderer and PlayerFlags530.Appearance fixtures.
 * Pinned upstream 88f3482. No client assets or cache archives are opened.
 */
import java.util.Arrays;
import java.util.HexFormat;
public final class LocalAppearance530Reference {
    static final class Buffer {
        byte[] data = new byte[1024]; int bit;
        void bits(int count, int value) {
            for (int i = count - 1; i >= 0; i--, bit++)
                data[bit >> 3] |= ((value >>> i) & 1) << (7 - (bit & 7));
        }
        void align() { bit = (bit + 7) & ~7; }
        void p1(int n) { bits(8, n); }
        void p2(int n) { p1(n >>> 8); p1(n); }
        byte[] bytes() { return Arrays.copyOf(data, (bit + 7) / 8); }
    }
    static byte[] appearance(int hair, int color) {
        Buffer b = new Buffer();
        b.p1(0); b.p1(255); b.p1(255);
        for (int part : new int[] {0, 0, 0, 0, 274, 0, 282, 292, 256 + hair, 289, 298, 266}) {
            if (part == 0) b.p1(0); else b.p2(part);
        }
        b.p1(color); for (int i = 0; i < 4; i++) b.p1(0);
        b.p2(1);
        long name = 0;
        for (char c : "alice".toCharArray()) name = name * 37 + c - 'a' + 1;
        for (int shift = 56; shift >= 0; shift -= 8) b.p1((int)(name >>> shift));
        b.p1(3); b.p1(3); b.p1(255); b.p1(0);
        return b.bytes();
    }
    static void emit(String name, boolean moved, int hair, int color) {
        Buffer b = new Buffer();
        b.bits(1, 1);
        b.bits(2, moved ? 3 : 0);
        if (moved) {
            b.bits(7, 50); b.bits(1, 1); b.bits(2, 0); b.bits(1, 1); b.bits(7, 54);
        }
        b.bits(8, 0); b.bits(11, 2047); b.align();
        byte[] body = appearance(hair, color);
        b.p1(4); b.p1(body.length + 128);
        for (byte value : body) b.p1(value);
        System.out.println(name + " " + HexFormat.of().formatHex(b.bytes()));
    }
    public static void main(String[] args) {
        emit("login-default", true, 0, 0);
        emit("stationary-hair", false, 1, 0);
        emit("stationary-color", false, 1, 20);
    }
}
