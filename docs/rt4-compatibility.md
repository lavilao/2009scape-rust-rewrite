# RT4 compatibility

`rs2009-server` and `rs2009-client` are independently runnable. They currently
speak the native protocol implemented by `rs2009-protocol`, not the complete
revision-530 wire protocol. The original cache is shared game data, not a
network compatibility layer.

| Client | Server | Status |
| --- | --- | --- |
| Rust | Rust | Supported with standalone binaries or the launcher |
| RT4 Java | Original 2009Scape Java | Upstream setup |
| RT4 Java | Rust | Not supported yet |
| Rust | Original 2009Scape Java | Not supported yet |

The original references are [rt4-client](https://gitlab.com/2009scape/rt4-client)
and [2009scape](https://gitlab.com/2009scape/2009scape). In particular, use
`LoginManager.java` and `Protocol.java` in RT4 and the original server's
`core.net` producers and packet repositories. Copying an RT4 jar into the
launcher directory changes which executable is opened, not the protocol.

For interoperability, port and test these boundaries in order:

1. World-list/JS5 bootstrap and the original revision-530 login request, reply,
   and ISAAC key setup. Keep native framing separate from RT4 framing.
2. Revision-530 opcode sizes and byte transforms, region rebuilds, bit-packed
   player/NPC updates, and the original widget, item, skill and chat packets.
3. Test both mixed-language directions for login, map loading, movement,
   inventory and logout, alongside the native client/server tests.
