# How Stand's engraving was tuned

A search set Stand's spacing, text sizes and line weights, and the size and weight of every Alto glyph. It rates pages with a model of reading built on published limits of eyesight. **No reader has tested the result.**

## What makes a page good

| Good | Bad | Measure |
| --- | --- | --- |
| Symbols large enough to read | Symbols near the limit of acuity | Height, from 5′ of arc (nothing) to 12′ (full marks), or 18′ in large print |
| White space around each symbol | Crowding and collisions | Distance to the nearest other ink, from 1′ (nothing) to 5′ (full marks) |
| A mark that belongs to one note or staff | A mark that could belong to a neighbor | Distance to its own note or staff against the next one |
| Even spacing in time | Equal notes with unequal widths | Widths of all pairs of durations in a line |
| Many bars on a page | Page turns | Paper used at a fixed staff size |

A symbol scores the product of the first three measures. A score adds half the logarithm of its rhythm and pays a price for the logarithm of its paper. Sizes assume an 8.4 mm staff read from 70 cm.

The price sets how tight the pages are. At 0.45 legibility stayed level with the version before. We chose 1.6, near the knee of the curve: up to there 1% less paper costs about 0.6% of legibility, and beyond it the tighter settings we found cost 1% to 2%.

| Setting | Whole pages, 4,285 real scores | Legibility, 3,250 real scores |
| --- | ---: | ---: |
| Before paper had a price | 30,008 | 0.682 |
| Price 0.45 | 25,876 (−14%) | 0.682 |
| Price 1.6, used in 0.5.0 | 24,211 (−19%) | 0.664 (−2.6%) |
| Tuned again for 0.5.1 | 24,125 (−20%) | 0.660 (−3.3%) |
| **Tuned to lead for 0.6.0** | **21,671 (−28%)** | **0.557 (−18%)** |

A mark as near to a neighbor as to its owner counts as a coin toss, and a staff counts as part of its system only while its neighbors stand clearly farther away than its own lines.

### Tuned again for 0.5.1

- **From page 2 on, 0.5.0 left only 0.06 spaces above the music.** The top margin was in the search by mistake, and most printers would clip music that high. It is 1.5 spaces again, and out of the search. That costs about 1% more pages.
- New rules give long rests, measure repeats and tremolo strokes the room they need.
- Six more searches started from the 0.5.0 values, scattered values and a tighter layout they found. We used one that takes 2.5% less paper than 0.5.0 on the 3,250 scores and loses 0.7% of legibility. The next two lost about 0.8% for each 1% of paper.
- Equal notes vary more in width: 7.6% within a line, against 6.6% in 0.5.0. That made Stand the least even of the six programs compared in the README.

### Tuned to lead for 0.6.0

The goal changed: lead the five other programs wherever possible, and come second elsewhere. **The model says this costs legibility.** Against 0.5.1, Stand fills 10% fewer pages and scores 16% lower. That is about three times the price of paper we chose for 0.5.0. No reader has tested whether the difference shows.

What changed in the layout:

- Each staff and each line of lyrics reserves only the room it needs. Before, the widest sign on any staff widened the gap for all of them.
- Accidentals and ledger lines tuck in beside notes at other heights, and signs use the stretch of their gap before they widen it.
- A crowded word may slide up to one space off the middle of its note. Two words always stand a word space apart.
- Two voices share a head that looks the same in both. Otherwise one moves aside, so that no stem runs through the other voice.
- Rests, clef changes, flags and time signatures keep clear of the stems, accidentals and barlines beside them.

What changed in the search:

- Lyrics may not go below 2.2 spaces, just larger than Verovio's and MuseScore's. LilyPond's are larger still. Matching them would cost about 17% more pages and the lead on songs.
- Evenness counts ten times as much, and is stricter: equal notes lose all credit when one is a third narrower. A note twice as long need only be a fifth wider.
- Paper costs 2 for most scores and 6.5 for songs, where the lead is hardest to win. At 1.6 and 4.5, songs fell to second place and legibility rose only 2%.

Most of the loss is white space: ledger lines stick out less, and flags, accidentals and dynamics stand closer to their neighbors. Some signs also shrank to pay for the larger lyrics:

| Sign | Size against 0.5.1 |
| --- | ---: |
| Lyrics | +46% |
| Clef changes | −25% |
| Dynamics | −20% |
| Words such as *cresc.* | −18% |
| Tuplet numbers, bar numbers and fingerings | −16% |
| Notes, rests, accidentals, opening clefs and key signatures | unchanged |

We chose among the last searches by their results on the scores in the README's chart, so those numbers favor Stand a little. On scores no search or comparison had used, Stand took 2% less paper than Verovio on 90 songs (95% interval 0% to 4%) and 12% less on 120 others (2% to 19%).

## What matters most

Half of a symbol's weight is its share of the sound: how long the music sounds wrong if a reader misses it. A quarter is how often scores print it, and a quarter the root of that, so that rare and silent signs still count.

| Sign | Share of the sound in 400 real scores |
| --- | ---: |
| Notes, with their dots, flags, ties, accidentals and ledger lines | 36% |
| Clefs | 21% |
| Tempo marks | 18% |
| Rests | 7% |
| Dynamics | 5% |
| Key signatures | 4% |
| All others | 9% |

A wrong pitch lasts for its note, a wrong length until the next barline, and a wrong clef, key or dynamic until the next one.

## How the search works

1. It moves one number at a time, up and down, and halves the step when nothing helps.
2. When a change fails, it tries to repair it with other numbers that affect the same marks. It finds them by measurement. An ending's number, for example, can only grow if its bracket rises.
3. It refuses any change that makes a kind of mark collide more often than before tuning, or makes labels overlap or leave the page.
4. It restarts from scattered values, because moving one number at a time gets stuck. We kept the best result, which no single step improved.

Three sizes have a floor, since the search would shrink them: lines of text never touch, an ending’s number stays 1′ above the notes, and a multimeasure rest is at least twice as long as it is tall.

Glyphs and drawn strokes have their own objective: how well a simulated eye (Watson and Ahumada's contrast sensitivity) notices a sign and tells it from similar ones, at three viewing sizes. Five rules keep it honest:

- Reading stops improving somewhere between 3 and 10 times threshold contrast, so the search averages over 4, 6, 10 and no limit.
- Readers know a sign by its usual shape and size. A distorted sign matches that memory less well and loses in proportion.
- The layout sets the price of larger or heavier signs, measured from 0.64 to 1.56 times their size.
- The font has one weight. A sign pays for straying from it, so only signs that matter more can be a little bolder. The price is about the highest that costs no reading speed (0.02% at most).
- Strokes keep apart, and no link gets thinner than 0.08 spaces or, if that was thinner, than in the untuned font.

## Data

| Scores | Count | Use |
| --- | ---: | --- |
| Real, and generated with rare signs, crowded marks or elisions | 500 | Tuning |
| Real, in each other view | 80–130 (27 chord charts) | Tuning that view's own numbers |
| Real | 1,035 | Checks during development |
| Real TAB | 160 | Checks during development |
| Generated | 360 | Checks during development |
| Real | 3,250 | Final check, and the choice of paper price |

The real scores come from PDMX, public test cases and score exports.

## Results

These are for 0.5.0, except where noted. At the same staff size, against the version tuned before paper had a price:

| Set | Paper | Legibility before | After |
| --- | ---: | ---: | ---: |
| 3,250 real scores | −25% | 0.682 | 0.664 |
| 1,035 real scores | −25% | 0.682 | 0.664 |
| 160 TAB scores | −26% | 0.614 | 0.588 |
| 200 generated scores with rare signs | −14% | 0.705 | 0.689 |
| 160 generated scores with crowded marks | −12% | 0.730 | 0.716 |
| 300 real scores in large print | −24% | 0.478 | 0.454 |

- **Whole pages fell 19%**, from 30,008 to 24,211 over the 4,285 real scores, and 18% in large print over 300 scores.
- Legibility averages scores and kinds of sign. On the 3,250 scores the average kind fell from 0.710 to 0.702 and the average score from 0.663 to 0.625, mostly from tighter rhythm and clearance. Symbols kept their size within 0.5%.
- Large print and TAB lost the most legibility, 5% and 4%. They share most of their numbers with the standard view, and their own numbers were tuned at a price of 0.45.
- On the 170 scores without TAB in the comparison, Stand 0.6.0 uses 721 pages of paper, counting a last page only as far as its music. Stand 0.5.1 used 792, Verovio 857, OSMD 932, MuseScore 936 and alphaTab 967. LilyPond drew only 138 of them. On those it used 406, Stand 358 and Verovio 418. On all 40 songs Stand uses 156 and Verovio 158. (The 0.5.1 edition of this report set Stand's whole pages against the others' paper.)
- Stroke weights stray 4.5% from the font’s common weight, against 20.5% before, at the same reading speed.
- In a separate check on 120 drawn scores, ink on ink rose from 0.12% to 0.14% of all ink.
- In 9,490 real scores drawn with 0.6.0, no label overlaps another and nothing leaves the page.

Much of the saving comes from two layout rules. Text now takes its real width in Times, where most letters used to reserve half as much again. And a page shares its spare height among its staves as well as its systems, so staves can start closer together.

## What the search cannot decide

- **Unmoved.** The search tried the slash notehead and the mensural black notehead at other sizes and kept both, apart from the width that all noteheads share.
- **Limits.** Digits and the common-time sign fill two spaces and can grow no taller. Triangle and diamond noteheads and the grace slash stopped at the edge of the range searched, as did the sizes of grace notes, cue notes, fingerings, bar numbers, part names and subtitles.
- **Fixed by hand.** Page margins (in 0.5.0, all but the top one), fret diagrams and the height of a hyphen stayed as they were. The objective would shrink margins to nothing, and the typeface sets the hyphen.
- **Rank.** Grace notes, credits and signs set in text would outgrow the notes, so they sit at a fixed limit.
- **Contrast.** Line weights and rests depend on where reading stops improving. A limit of 4 times threshold favors thinner strokes than no limit.
- **Evenness.** The weights are measured against the font as first drawn, half as strokes on the page and half in proportion to each sign. That split is a judgment.
- **Style.** The model knows nothing about beauty or habit.

## Sources

- [Watson and Ahumada, contrast sensitivity](https://pesquisa.bvsalud.org/bvsvs/resource/pt/mdl-16356081)
- [Legge and Bigelow, print size](https://pmc.ncbi.nlm.nih.gov/articles/PMC3428264/)
- [Legge, Rubin and Luebker, contrast in reading](https://legge.dl8.umn.edu/sites/legge.psych.umn.edu/files/2020-08/psychophysics_of_reading-v._the_role_of_contrast_in_normal_vision_legge_rubin_luebker_1987.pdf)
- [Wong and Gauthier, crowding in music reading](https://pmc.ncbi.nlm.nih.gov/articles/PMC3394230/)
- [Stenberg and Cross, white space in music reading](https://pmc.ncbi.nlm.nih.gov/articles/PMC6439220/)
