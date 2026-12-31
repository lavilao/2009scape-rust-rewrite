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
RS2009_CACHE=/path/to/cache cargo test -p rs2009-client --lib game::chat::tests -- --include-ignored
```

`rust/tests/cache-hud-effects-fetch.py` can prepare a sparse verification cache from the trusted reference repository. Its requests are restricted to selected HUD sprites, font metrics, non-musical sound effects and the corresponding reference tables.

## Chat footer

Interface 751 retains its original 519 by 23 layout. The eight buttons start at x=5, 62, 119, 176, 233, 290, 347 and 404 with a one-pixel top inset. Small buttons are 56 by 22 and Report Abuse is 111 by 22. Narrow chat frames scale the button bounds horizontally.

The footer uses sprites 1019–1025 for normal, hovered, blue unread, selected, selected and hovered, large normal and large hovered states. Script 178 gives selection and hover precedence over unread alerts. All, Game and Report Abuse use one centered text line. The remaining channels use two 11-pixel rows with the original p11_full masks, advances and black shadow. Their name row is vertically centered and their mode row is top aligned.

Unread alerts follow scripts 179–183 and 192. A message outside the current view starts a 249-cycle counter. Client cycles are 20 milliseconds, with graphic updates every 25 cycles. The timer stops at 25 and retains its final blue graphic. Additional messages leave an active alert running. Selecting a channel clears its alert and selecting All clears every alert. Public speech is classified after its paired history and overhead events so it never creates a spurious Game alert. Split private messages retain the existing separate overlay and do not alert the footer.

Private displays its server-synchronized On, Friends or Off setting with the original green, yellow or red text. Public, Clan and Trade display green On because the native transport accepts their delivered messages without a privacy filter. Assist displays red Off because the assistance service is unavailable. Those four labels are read-only indicators of current native capabilities. They do not expose configurable delivery modes. Invalid private-mode values retain an explicit N/A label. Original mode color mapping also covers cyan Hide for future Public support. Footer selection changes the local history view. Assist has an empty local view, while assistance and Report Abuse services remain unimplemented. Mode changes remain available through the existing Friends tab for Private. Original footer context menus, resizable selected-channel collapse and tutorial restrictions remain outstanding.

To add only missing footer sprites to an existing sparse cache, run the downloader with an explicit list.

```sh
python3 rust/tests/cache-hud-effects-fetch.py /path/to/trusted/reference /path/to/sparse/cache --sprites 1020 1021 1022 1023 1025
```

This requests only those index-8 groups and the index-8 reference table. It excludes font metrics, effects and music indexes. The offline downloader tests cover both selection modes and reject responses that ignore HTTP Range. When sprites are unavailable, fallback buttons preserve distinct normal, hovered, selected and unread colors. The optional cache test checks a golden framebuffer checksum against an independent cache decoder and interface-751 renderer across 126 footer combinations, covering both widths, every selection, hover, private modes and persistent unread graphics.

To independently recompute the footer checksum from selected decoded groups, run

    python3 rust/tests/hud-footer-reference.py /path/to/sparse/cache

The renderer reads only the original sprite groups and font metrics. Its
legacy-label switch reproduces the previous N/A-label checksum, which verifies
the reference before updating the native capability labels.

## Additional chat behavior

Issue #62 covers the cache-backed chat background and tabs, status orbs,
compass and a working cache-free fallback. The checks cover that artwork,
status sprite composition, arithmetic, numeral and label rendering, footer
geometry, hover precedence, message classification and unread timing. The
behavioral gaps above and the embedded font used for chat history and input
remain documented separately. Full-screen pixel parity is still unverified.
