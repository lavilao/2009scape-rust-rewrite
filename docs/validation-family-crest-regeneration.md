# Family Crest combat timing regression

The complete workspace at 16a37ca36f3f13d747367eeb494beec2b95d675e finished
with exit 101. Its one failing case was the Family Crest public supply/combat
route. The failure showed Chronozon at one HP, elemental mask seven and the
fourth Blast still missing. All 26 TCP tests passed.

The route fixture advanced player and combat ticks while omitting family_tick.
That omitted the existing source-backed one-HP regeneration every 101 ticks.
Delayed earlier Blasts can reduce Chronozon to one HP before the last element.
The original lethal-hit prohibition then rejects the missing element until
regeneration permits a positive nonlethal impact. The fixture exhausted its
Fire runes while waiting for regeneration it was never executing.

Both fixture combat loops now execute family_tick after tick_combat, preserving
the relative ordering in the normal world step. This also exercises encounter
movement and cleanup through the existing implementation. Production combat,
regeneration, damage rolls and lethal-hit rules are unchanged.

A deterministic regression starts the three-element encounter at one HP. It
checks rejection one tick before regeneration, recovery at the exact due tick,
rescheduling by 101 ticks, acceptance of a positive nonlethal fourth Blast and
subsequent permission for lethal damage. All 16 Family Crest tests passed.
The complete supply/combat route then passed ten consecutive independent runs.
No source reward, damage gate or assertion was removed to obtain those results.
