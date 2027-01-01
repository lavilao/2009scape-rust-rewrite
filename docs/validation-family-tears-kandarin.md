# Family Crest, Tears of Guthix and Kandarin validation

Validated on January 1, 2027 against source revision
88f3482b0f86f9d8e22bab6172950c664d512d33.

## Integrated behavior

Family Crest now uses source quest stages, the Witchaven lever puzzle, ordinary
supply acquisition, perfect jewellery production, four positive elemental Blast
impacts, private Chronozon loot, exactly-once rewards and gauntlet conversions.
Chronozon restores one HP every101ticks following SkillRestore.kt. The timed
Tears activity uses preparation, its six-day plus new-story gate, streams,
drinking reward, persisted snapshots and a native scoreboard. Kandarin adds
Bert sand, four staff enchantments, cannon purchase and gated passages.

## Executed verification

| Check | Result |
| --- | --- |
| Client library including scoreboard lifecycle and journal |271 passed,26 optional tests ignored |
| Native TCP integration |26 passed |
| Protocol library after source-catalog fixture correction |171 passed,7 optional tests ignored |
| Save library |33 passed |
| Config and launcher |14 and7 passed |
| Integrated server library before final tutorial fixture correction |496 passed,1 failed,2 optional tests ignored |
| Final Family-focused server run including source healing regression |19 passed |
| Final Tutorial Island dough regression with an island-position fixture |1 passed |
| Source music catalog metadata comparison |Passed,576 named IDs |
| Formatting and whitespace |Passed |

The initial full workspace run exposed two protocol assertions that still
expected the condensed Juna NPC and scenery IDs. Those assertions now check the
source Juna object,43QP gate,1000Crafting XP and consumed bowl. Its older Family
combat route also failed once before the improved route and health-restoration
work. The later integrated library run passed the complete Family route and
all Kandarin and Tears checks. Its only server failure was a tutorial regression
fixture placed on the mainland, where tutorial advancement correctly refuses to
run. Moving that fixture to Tutorial Island made it pass. The final focused
runs cover these corrections. A single clean full-workspace execution after the
last corrections has not yet completed.

The logs are retained locally under ~/.cache/rs2009-validation using the
family-tears-kandarin prefix and family-final-regressions.log.

## Review fixes and remaining scope

Independent review found equipped-input duplication, tutorial recipe dispatch
blocking and missing RT4 private crest visibility. Backpack-only consumption,
tutorial dispatch and authenticated personal zone snapshots now have regression
tests. A separate static review confirmed the three corrections.

Geometry adapters and summarized quest dialogue remain documented in each quest
ledger. Full installed-cache walking routes and pixel comparison are unverified.
RT4 still lacks complete quest/interface parity and the Tears scoreboard is
native-only. This batch does not close the remaining regional quest or protocol
issues. The jukebox audit documents source metadata without retrieving music.
The Golem and Nature Spirit work belongs to subsequent batches.
