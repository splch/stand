# How Stand's engraving was tuned

A search set Stand's spacing, text sizes and line weights, and the size and weight of every Alto glyph. It rates pages with a model of reading built on published limits of eyesight. **No reader has tested the result.**

## What makes a page good

| Good | Bad | Measure |
| --- | --- | --- |
| Symbols large enough to read | Symbols near the limit of acuity | Height, from 5′ of arc (nothing) to 12′ (full marks), or 18′ in large print |
| White space around each symbol | Crowding and collisions | Distance to the nearest other ink, from 1′ (nothing) to 5′ (full marks) |
| A mark that belongs to one note or staff | A mark that could belong to a neighbor | Distance to its own note or staff against the next one |
| Even spacing in time | Equal notes with unequal widths | Widths of all pairs of durations in a line |
| Many bars on a page | Page turns | Every version is printed on the same amount of paper |

A symbol scores the product of the first three measures. A score adds half the logarithm of its rhythm. Looser spacing uses more paper and so prints everything smaller, which makes white space earn its cost. Sizes assume an 8.4 mm staff read from 70 cm.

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

Glyphs and drawn strokes have their own objective: how well a simulated eye (Watson and Ahumada's contrast sensitivity) notices a sign and tells it from similar ones, at three viewing sizes. Three rules keep it honest:

- Reading stops improving somewhere between 3 and 10 times threshold contrast, so the search averages over 4, 6, 10 and no limit.
- Readers know a sign by its usual shape and size. A distorted sign matches that memory less well and loses in proportion.
- The layout sets the price of larger or heavier signs, measured from 0.64 to 1.56 times their size.

## Data

| Scores | Count | Use |
| --- | ---: | --- |
| Real | 400 | Tuning |
| Generated, with rare signs, crowded marks or elisions | 116 | Tuning |
| Real, in each other view | 80–130 (27 chord charts) | Tuning that view's own numbers |
| Real | 1,035 | Checks during development |
| Real TAB | 160 | Checks during development |
| Generated | 360 | Checks during development |
| Real | 3,250 | Final check, run twice |

The real scores come from PDMX, public test cases and score exports.

## Results

Scores run from 0 to 1 and compare both versions on the same amount of paper. None of these sets was used for tuning.

| Set | Before | After |
| --- | ---: | ---: |
| 3,250 real scores | 0.453 | 0.614 |
| 1,035 real scores | 0.451 | 0.613 |
| 160 TAB scores | 0.392 | 0.544 |
| 200 generated scores with rare signs | 0.474 | 0.649 |
| 160 generated scores with crowded marks | 0.534 | 0.637 |

- Of the 3,250 real scores, 2,896 improved and 354 got worse.
- **At the same staff size, music takes 3% more pages**: 35,034 against 33,973 over 5,205 scores. Larger text and clearer marks were worth it.
- The gain held on 300 scores when each assumed constant, such as the viewing distance, changed by a fifth to a factor of two.
- In a separate check on drawn pages, ink on ink fell from 0.18% to 0.13% of all ink in real scores, and from 0.78% to 0.08% in crowded ones.
- No label overlaps another or leaves the page in any of the 5,205 scores. Two overlapped before.

The final check exposed three faults that became rules: a small line under a large title, a fingering or *cresc.* under a TAB staff, and a rest under a beam. The weights by sound came later, so everything was tuned and checked once more.

## What the search cannot decide

- **Unmoved.** The search tried the slash notehead and the mensural black notehead at other sizes and kept both, apart from the width that all noteheads share.
- **Limits.** Digits and the common-time sign fill two spaces and can grow no taller. Triangle and diamond noteheads, the brace, square brackets and the grace slash stopped at the edge of the range searched, as did some stroke weights.
- **Fixed by hand.** Page margins, fret diagrams and the height of a hyphen stayed as they were. The objective would shrink margins to nothing, and the typeface sets the hyphen.
- **Rank.** Grace notes, credits and signs set in text would outgrow the notes, so they sit at a fixed limit.
- **Contrast.** Line weights and rests depend on where reading stops improving. A limit of 4 times threshold favors thinner strokes than no limit.
- **Style.** The model knows nothing about beauty or habit.

## Sources

- [Watson and Ahumada, contrast sensitivity](https://pesquisa.bvsalud.org/bvsvs/resource/pt/mdl-16356081)
- [Legge and Bigelow, print size](https://pmc.ncbi.nlm.nih.gov/articles/PMC3428264/)
- [Legge, Rubin and Luebker, contrast in reading](https://legge.dl8.umn.edu/sites/legge.psych.umn.edu/files/2020-08/psychophysics_of_reading-v._the_role_of_contrast_in_normal_vision_legge_rubin_luebker_1987.pdf)
- [Wong and Gauthier, crowding in music reading](https://pmc.ncbi.nlm.nih.gov/articles/PMC3394230/)
- [Stenberg and Cross, white space in music reading](https://pmc.ncbi.nlm.nih.gov/articles/PMC6439220/)
