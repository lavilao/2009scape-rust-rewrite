/* Source-port metadata fixtures for Decoders530.NPC_ACTION_1 through _5.
 * The transform definitions follow IoBuffer.getLEShort and getShortA.
 */
import java.util.HexFormat;
public final class NpcOptions530Reference {
    public static void main(String[] args) {
        for (int index : new int[]{0, 1, 127, 128, 255, 256, 0x1234, 65535}) {
            int hi = index >>> 8, lo = index & 255;
            int[] ops = {78, 3, 148, 30, 218};
            byte[][] bodies = {
                {(byte)lo, (byte)hi}, {(byte)(lo + 128), (byte)hi},
                {(byte)hi, (byte)(lo + 128)}, {(byte)hi, (byte)lo},
                {(byte)lo, (byte)hi}
            };
            for (int option = 0; option < 5; option++) {
                System.out.println(ops[option] + " " + index + " " +
                    HexFormat.of().formatHex(bodies[option]));
            }
        }
    }
}
