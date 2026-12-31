# Revision 530 HUD verification

The native HUD uses index-8 artwork from the user's revision-530 cache when available. Without a cache it draws fallback panels and orbs.

## Status orbs

The reference is 2009Scape revision `88f3482b0f86f9d8e22bab6172950c664d512d33`, specifically interfaces 747–750 and client scripts 805, 806, 807 and 817.

- Health, Prayer and Summoning draw their colored 31-pixel canvas, then cover the top with sprite 1245. This preserves the original dark texture and transparent padding.
- The covered height is `31 - floor(31 * current / base)`, clamped to zero when current reaches or exceeds the base level. The calculation uses the current points directly. Converting through an integer percentage first loses a row for some values.
- The base level is derived from cumulative XP. Temporary point boosts fill the meter, and resource drains retain the permanent XP level.
- Numeric colors use the original discrete thresholds. Values above 75 percent are green, above 50 are yellow, above 25 are orange `0xff981f`, and the remainder are red. Run energy uses the same thresholds.
- Run uses the complete sprite 423 or 1457 according to its enabled state. Its graphic is not clipped as a resource meter.
- Numeric text is centered at x=43 within the health, prayer and summoning components and x=41 within the run component, matching their authored component bounds.
- With cache artwork present, status numbers use the original `p11_full` glyph masks from index 8 and metrics from index 13, resolved by archive name. The font is loaded once when first needed. Its masks, variable advances, paragraph padding and black shadow follow `Font.renderParagraphAlpha` and `SoftwareFont`. If the font or artwork is unavailable, the embedded font remains available for fallback rendering.

The tests exercise every current value from 0 through 255 against base levels 1 through 99. The optional cache tests compare every framebuffer pixel for all 32 fill heights of all three resource graphics, including the textured empty overlay. Font tests cover simple and contour-based metrics, directional kerning, signed-byte contour accumulation, transparent glyph pixels, shadows, centering and clipping. A cache test compares a golden checksum of all 256 numeral strings in three placements against an independent reference-cache decoder.

## Running the checks

From `rust`, run the following commands with a cache containing the referenced index-8 groups and the `p11_full` index-13 metrics.

```sh
RS2009_CACHE=/path/to/cache cargo test -p rs2009-client --lib hud_icons::tests -- --include-ignored
RS2009_CACHE=/path/to/cache cargo test -p rs2009-client --lib bitmap_font::tests -- --include-ignored
```

`rust/tests/cache-hud-effects-fetch.py` can prepare a sparse verification cache from the trusted reference repository. Its requests are restricted to selected HUD sprites, font metrics, non-musical sound effects and the corresponding reference tables.

## Remaining fidelity work

Issue #62 remains open. Chat text still uses the embedded DejaVu font. The chat footer also needs the original pressed, hover and unread-button graphics from script 178, its two-line filter labels and their associated state. The current footer uses a tinted selection and one-line labels. The checks cover status sprite composition, arithmetic and numeral rendering. Full fixed-interface pixel parity remains unverified.
