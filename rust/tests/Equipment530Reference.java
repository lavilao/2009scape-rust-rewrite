/* Text-only port of Decoders530.IF_ITEM_OPT_1 and ContainerPacket.
 * Source revision 88f3482. No original client or cache is loaded.
 */
import java.io.ByteArrayOutputStream;
import java.util.HexFormat;
public final class Equipment530Reference {
    static final class Buffer {
        final ByteArrayOutputStream out = new ByteArrayOutputStream();
        void p1(int v) {out.write(v);}
        void p2(int v) {p1(v>>>8);p1(v);}
        void p2A(int v) {p1(v>>>8);p1(v+128);}
        void p4(int v) {p2(v>>>16);p2(v);}
        void emit(String name) {System.out.println(name+" "+HexFormat.of().formatHex(out.toByteArray()));}
    }
    static void remove(String name,int slot,int id,int hash) {
        Buffer b=new Buffer();
        b.p2A(slot);b.p2(id);b.p2(hash&65535);b.p2(hash>>>16);
        b.emit(name);
    }
    public static void main(String[] args) {
        remove("sword",3,1277,(387<<16)|28);
        remove("mixed",0x1234,0x9abc,0x11223344);
        remove("boundaries",65535,65535,-1);
        Buffer b=new Buffer();
        b.p2(387);b.p2(28);b.p2(94);b.p2(14);
        for(int slot=0;slot<14;slot++) {
            int amount=slot==3?1:slot==13?300:0;
            int id=slot==3?1278:slot==13?883:0;
            b.p1(128-(amount>254?255:amount));
            if(amount>254)b.p4(amount);
            b.p2(id);
        }
        b.emit("container");
    }
}
