"""Stand Alto master drawings. Cartesian coordinates, 250 units per staff space.

Each glyph supplies a SMuFL code, name, advance, and filled outline.
Combine shapes before rounding so the font and SVG share the same curves.
"""

from functools import reduce

import pathops
from fontTools.svgLib.path import parse_path

SPACE = 250
HEAD = 300
STEM = 33
DEFAULTS = dict(staffLineThickness=28, stemThickness=STEM, beamThickness=120, legerLineThickness=40)
# Stem heights at the right and left edges of each notehead.
JOINS = {
    "noteheadBlack": (34, -34),
    "noteheadHalf": (34, -34),
    "noteheadXBlack": (105, -105),
    "noteheadCircleX": (0, 0),
    "noteheadDiamondBlack": (0, 0),
    "noteheadTriangleUpBlack": (-111, -111),
    "noteheadSlashVerticalEnds": (108, -108),
}


def draw(d):
    path = pathops.Path()
    parse_path(d, path.getPen())
    return path


def join(*parts):
    return reduce(lambda a, b: pathops.op(a, b, pathops.PathOp.UNION), parts)


def cut(a, *holes):
    return pathops.op(a, join(*holes), pathops.PathOp.DIFFERENCE)


def place(p, x=0, y=0, sx=1, sy=1):
    return p.transform(sx, 0, 0, sy, x, y)


def box(left, bottom, right, top):
    return draw(f"M{left} {bottom}H{right}V{top}H{left}Z")


def oval(x, y, a, b=None):
    b = b or a
    circle = draw("M1 0C1 .5523 .5523 1 0 1S-1 .5523 -1 0S-.5523 -1 0 -1S1 -.5523 1 0Z")
    return place(circle, x, y, a, b)


def figures():
    # Short, heavy feet; the thin parts of the bowls fall between staff lines.
    zero = cut(oval(190, 0, 177, 244), oval(190, 0, 67, 200))
    one = draw("M43 114L166 239H247V-162C247 -196 261 -202 332 -203V-240H55V-203C126 -202 139 -196 139 -162V101L71 69Z")
    two = draw(
        "M14 -239C18 -125 79 -71 173 12C233 66 242 103 233 146C225 185 201 203 158 203C121 203 88 184 79 160C163 161 163 40 88 40C42 40 19 72 19 119C19 190 94 244 190 244C296 244 351 193 351 114C351 7 262 -15 165 -77L101 -124H252C289 -124 304 -111 318 -68L359 -76L333 -239Z"
    )
    three = draw(
        "M104 24C188 24 234 60 234 131C234 190 205 205 163 205C126 205 99 190 88 168C164 165 164 59 87 59C44 59 22 91 22 133C22 194 94 244 189 244C292 244 345 200 345 131C345 71 307 28 241 10C323 -2 361 -49 361 -111C361 -191 286 -244 177 -244C86 -244 14 -203 14 -128C14 -89 39 -57 81 -57C155 -57 162 -164 80 -172C99 -195 127 -204 164 -204C223 -204 244 -172 244 -110C244 -31 194 -18 104 -18Z"
    )
    four = draw(
        "M15 -52C72 25 123 146 148 239H271C234 135 166 41 82 -57H204V45L304 121V-57H365V-106H304V-163C304 -199 319 -202 353 -202V-240H144V-202C190 -202 204 -197 204 -163V-106H15Z"
    )
    five = draw(
        "M56 238H343L316 141H91L80 36C137 95 359 109 359 -80C359 -181 278 -244 171 -244C69 -244 14 -188 14 -127C14 -83 38 -58 78 -58C153 -58 158 -164 79 -170C95 -193 126 -205 163 -205C224 -205 246 -160 246 -84C246 35 150 45 63 -29L26 -15Z"
    )
    six = cut(
        draw(
            "M125 12C195 106 361 54 361 -91C361 -185 290 -244 197 -244C68 -244 15 -141 15 -13C15 154 95 244 218 244C310 244 354 189 354 137C354 99 327 73 288 73C220 73 206 171 286 180C264 210 209 212 177 190C143 166 126 108 125 12Z"
        ),
        oval(189, -92, 64, 112),
    )
    eight = cut(
        draw("M103 8C-33 83 8 244 194 244C356 244 404 103 279 19C433 -69 359 -244 184 -244C7 -244 -51 -85 103 8Z"),
        draw("M231 42C309 93 283 204 190 204C95 204 62 117 231 42Z"),
        draw("M148 -16C41 -84 90 -204 191 -204C309 -204 304 -86 148 -16Z"),
    )
    seven = draw("M26 238H359V185C252 28 216 -52 222 -239H94C96 -96 165 2 290 140H129C84 140 75 121 58 67H17Z")
    digits = [zero, one, two, three, four, five, six, seven, eight, place(six, 380, 0, -1, -1)]
    for i, p in enumerate(digits):
        yield 0xE080 + i, f"timeSig{i}", 380, p
    common = draw(
        "M393 -70C371 -191 302 -244 206 -244C78 -244 10 -135 10 0C10 147 101 244 222 244C317 244 385 187 385 115C385 60 356 32 311 32C231 32 221 155 307 164C287 209 206 212 170 169C113 101 114 -104 177 -167C224 -215 324 -188 351 -60Z"
    )
    yield 0xE08A, "timeSigCommon", 400, common
    yield 0xE08B, "timeSigCutCommon", 400, join(common, box(179, -350, 221, 350))


def clefs(eight):
    # The G clef spirals around the second line.
    spiral = draw(
        "M286 -125C128 -66 155 229 404 239C713 252 750 -236 373 -242C145 -246 0 -104 0 98C0 311 158 442 326 581C457 689 524 774 501 871C483 951 408 927 366 835C346 791 336 740 334 685L287 693C281 885 352 1015 447 1080C493 1049 556 955 556 804C556 614 428 481 270 352C138 244 79 145 79 36C79 -123 226 -204 369 -200C641 -192 633 128 409 128C262 128 221 -20 307 -91Z"
    )
    tail = draw(
        "M288 745C280 613 311 477 352 249L437 -288C470 -497 443 -582 316 -582C256 -582 216 -553 211 -518C355 -559 362 -334 222 -344C85 -355 84 -628 313 -628C488 -628 521 -497 484 -275L397 258C359 486 326 615 338 745Z"
    )
    g = join(spiral, tail)
    f = join(
        draw(
            "M0 -550C261 -393 370 -233 370 -4C370 129 327 212 224 212C143 212 89 163 78 98C138 145 231 104 231 12C231 -122 4 -151 4 35C4 172 108 256 248 256C422 256 518 145 518 -11C518 -268 310 -461 20 -589Z"
        ),
        oval(604, 125, 58),
        oval(604, -125, 58),
    )
    for code, name, base, width, x1, y1, x2, y2 in [
        (0xE050, "gClef", g, 656, 211, -768, 337, 1215),
        (0xE062, "fClef", f, 662, 234, -572, 165, 396),
    ]:
        yield code, name, width, base
        yield code + 2, name + "8vb", width, join(base, place(eight, x1, y1, 0.53, 0.47))
        yield code + 3, name + "8va", width, join(base, place(eight, x2, y2, 0.53, 0.47))
    wing = draw(
        "M200 0C262 27 292 95 315 196C376 60 520 60 520 277C520 394 492 459 406 459C374 459 355 446 349 433C436 433 456 305 362 293C318 288 282 321 282 368C282 453 367 501 458 501C578 501 658 410 658 281C658 106 521 37 401 82L361 0Z"
    )
    yield 0xE05C, "cClef", 660, join(box(0, -500, 117, 500), box(166, -500, 207, 500), wing, place(wing, sy=-1))
    yield 0xE069, "unpitchedPercussionClef1", 412, join(box(0, -250, 134, 250), box(278, -250, 412, 250))
    t = draw("M0 0V-76H119V-300H211V-76H330V0Z")
    a = cut(draw("M0 -300L111 0H219L330 -300H239L219 -238H111L91 -300Z"), draw("M130 -180H200L165 -62Z"))
    b = cut(
        draw("M15 0H195C317 0 345 -107 265 -142C359 -175 330 -300 192 -300H15Z"),
        draw("M103 -56V-119H178C236 -119 236 -56 178 -56Z"),
        draw("M103 -175V-244H188C250 -244 250 -175 188 -175Z"),
    )
    tab = join(place(t, y=516), place(a, y=150), place(b, y=-216))
    yield 0xE06D, "6stringTabClef", 495, place(tab, sx=1.5, sy=1.73)
    yield 0xE06E, "4stringTabClef", 396, place(tab, sx=1.2, sy=1.07)


def accidentals():
    flat = cut(
        draw("M0 413L44 433V104C151 202 294 92 178 -40C129 -96 65 -133 0 -175Z"),
        draw("M44 39V-92C183 0 150 150 44 39Z"),
    )
    natural = draw("M0 326L41 342V112L187 171V-321L146 -337V-107L0 -166Z")
    yield 0xE260, "accidentalFlat", 222, flat
    yield 0xE261, "accidentalNatural", 187, cut(natural, draw("M41 25V-65L146 -23V67Z"))
    bar = draw("M0 -90L242 0V81L0 -9Z")
    sharp = join(box(43, -341, 80, 297), box(162, -297, 199, 341), place(bar, y=121), place(bar, y=-112))
    yield 0xE262, "accidentalSharp", 242, sharp
    reverse = place(flat, x=222, sx=-1)
    yield 0xE280, "accidentalQuarterToneFlatStein", 222, reverse
    yield 0xE281, "accidentalThreeQuarterTonesFlatZimmermann", 400, join(reverse, place(flat, x=178))
    for code, name, count in [(0xE282, "QuarterToneSharpStein", 1), (0xE283, "ThreeQuarterTonesSharpStein", 3)]:
        width = 120 * count + 60
        bars = [place(bar, y=y, sx=width / 242) for y in (121, -112)]
        stems = [box(x - 18, -315, x + 18, 315) for x in range(90, width, 120)]
        yield code, "accidental" + name, width, join(*bars, *stems)
    yield 0xE460, "accidentalKoron", 295, draw("M0 370H40V54L295 158V92L40 -12V-180H0Z")
    yield 0xE461, "accidentalSori", 320, join(box(140, -310, 180, 310), draw("M0 153L320 0L0 -153V-85L190 0L0 85Z"))
    yield (
        0xE263,
        "accidentalDoubleSharp",
        248,
        draw(
            "M0 124H82L93 70L124 35L155 70L166 124H248V42L194 31L159 0L194 -31L248 -42V-124H166L155 -70L124 -35L93 -70L82 -124H0V-42L54 -31L89 0L54 31L0 42Z"
        ),
    )
    yield 0xE264, "accidentalDoubleFlat", 394, join(flat, place(flat, x=174))
    slash = place(bar, sx=0.95, sy=0.69)
    yield 0xE442, "accidentalBakiyeFlat", 287, join(place(flat, x=65), place(slash, y=252))
    yield 0xE440, "accidentalBuyukMucennebFlat", 287, join(place(flat, x=65), place(slash, y=252), place(slash, y=370))
    yield 0xE447, "accidentalBuyukMucennebSharp", 320, join(place(sharp, x=39), place(bar, sx=1.32, sy=0.75))


def shapes():
    triangle = draw("M0 125H300V-125Z")
    diamond = draw("M0 0L150 145L300 0L150 -145Z")
    for code, name, path, anchor in [
        (0xE1B0, "Round", oval(150, 0, 150, 125), (0, 0)),
        (0xE1B2, "Square", box(0, -125, 300, 125), (110, -110)),
        (0xE1B4, "TriangleRight", triangle, (110, 115)),
        (0xE1B6, "TriangleLeft", place(triangle, 300, 0, -1, -1), (-115, -110)),
        (0xE1B8, "Diamond", diamond, (0, 0)),
        (0xE1BA, "TriangleUp", draw("M0 -120L150 145L300 -120Z"), (-110, -110)),
        (0xE1BC, "Moon", draw("M0 115H300C300 -215 0 -215 0 115Z"), (100, 0)),
        (0xE1BE, "TriangleRound", draw("M0 90Q150 185 300 90L150 -155Z"), (85, 85)),
    ]:
        hollow = cut(path, place(path, 63, anchor[0] * 0.27, 0.58, 0.58))
        for i, (suffix, outline) in enumerate([("White", hollow), ("Black", path)]):
            glyph = "noteShape" + name + suffix
            JOINS[glyph] = anchor
            yield code + i, glyph, HEAD, outline
    yield 0xE990, "chantPunctum", HEAD, box(0, -120, 300, 120)
    JOINS["mensuralNoteheadSemiminimaWhite"] = JOINS["mensuralNoteheadMinimaWhite"] = (0, 0)
    yield 0xE93C, "mensuralNoteheadMinimaWhite", HEAD, cut(diamond, place(diamond, 60, 0, 0.6, 0.6))
    yield 0xE93D, "mensuralNoteheadSemiminimaWhite", HEAD, diamond
    yield 0xE906, "chantCclef", 270, draw("M270 80H75V-80H270V-205H0V205H270Z")
    yield 0xE902, "chantFclef", 400, join(box(0, -100, 140, 240), box(205, 55, 400, 205), box(205, -205, 400, -55))


def rhythm():
    # Tilt the opening more than the head so a staff line leaves two visible gaps.
    black = draw("M0 -34C0 51 95 127 194 127C258 127 300 92 300 34C300 -51 205 -127 106 -127C42 -127 0 -92 0 -34Z")
    half = cut(
        black, draw("M35 -59C35 -113 119 -86 176 -52C224 -23 265 19 265 59C265 113 181 86 124 52C76 23 35 -19 35 -59Z")
    )
    whole = cut(oval(202, 0, 202, 127), oval(202, 0, 88, 95).transform(1, 0, -0.44, 1, 0, 0))
    yield (
        0xE0A0,
        "noteheadDoubleWhole",
        584,
        join(place(whole, x=90), *(box(x, -160, x + 32, 160) for x in [0, 58, 494, 552])),
    )
    yield 0xE0A2, "noteheadWhole", 404, whole
    yield 0xE0A3, "noteheadHalf", HEAD, half
    yield 0xE0A4, "noteheadBlack", HEAD, black
    cross = draw("M0 125H75L150 46L225 125H300L188 0L300 -125H225L150 -46L75 -125H0L112 0Z")
    yield 0xE0A9, "noteheadXBlack", HEAD, cross
    yield (
        0xE0B3,
        "noteheadCircleX",
        HEAD,
        join(cut(oval(150, 0, 150), oval(150, 0, 112)), place(cross, 51, 0, 0.66, 0.76)),
    )
    yield 0xE0BE, "noteheadTriangleUpBlack", HEAD, draw("M0 -119L150 139L300 -119Z")
    yield 0xE0DB, "noteheadDiamondBlack", HEAD, draw("M0 0L150 137L300 0L150 -137Z")
    yield 0xE100, "noteheadSlashVerticalEnds", HEAD, draw("M0 -244V-27L300 244V27Z")

    yield 0xE4E2, "restDoubleWhole", 132, box(0, 0, 132, 250)
    yield 0xE4E3, "restWhole", 290, box(0, -128, 290, 0)
    yield 0xE4E4, "restHalf", 290, box(0, 0, 290, 128)
    yield (
        0xE4E5,
        "restQuarter",
        274,
        draw(
            "M64 365L95 390L271 151L170 -16C151 -50 159 -66 185 -100L268 -211L244 -239C73 -146 44 -270 154 -362L131 -390C-41 -299 -48 -101 131 -151L7 22L110 184C139 232 102 299 64 365Z"
        ),
    )
    # Stack extra flags above the last curve to clear the notehead and dot.
    single = draw("M0 9H33C60 -196 346 -334 219 -717L176 -702C281 -396 72 -260 0 -235Z")
    lobe = draw("M0 9H33C45 -119 343 -190 192 -463L156 -435C247 -241 69 -201 0 -174Z")
    hook = draw("M0 0C0 108 167 100 158 -15C206 -11 233 25 259 65L289 46C237 -83 0 -161 0 0Z")
    for i, value in enumerate(["8th", "16th", "32nd", "64th", "128th", "256th"]):
        flag = (
            single
            if not i
            else join(
                box(0, -20, STEM, 203 * i), place(single, sy=0.78), *(place(lobe, y=203 * k) for k in range(1, i + 1))
            )
        )
        shift = -203 if i else 0
        yield 0xE240 + 2 * i, "flag" + value + "Up", 260, place(flag, y=shift)
        yield 0xE241 + 2 * i, "flag" + value + "Down", 280, place(flag, y=-shift, sx=1.08, sy=-1)
        # One bead per subdivision, always centred in a space.
        top = 125 + (i // 2) * 250
        x = 244 + i * 61
        shaft = draw(f"M{x} 45h44l{-108 - i * 61} {-393 - i * 250}h-51Z")
        yield (
            0xE4E6 + i,
            "rest" + value,
            x + 45,
            place(join(shaft, *(place(hook, 61 * k, (k - i) * 250) for k in range(i + 1))), y=top),
        )
    stem = box(HEAD - STEM, 34, HEAD, 850)
    yield 0xECA3, "metNoteHalfUp", HEAD, join(half, stem)
    yield 0xECA5, "metNoteQuarterUp", HEAD, join(black, stem)
    yield 0xECA7, "metNote8thUp", 530, join(black, stem, place(single, HEAD - STEM, 850))


def letters():
    # Slant all dynamics equally. Tuck the next letter into the waist of f.
    entry = draw("M-20 167C-1 247 31 275 69 275C97 275 117 251 117 209V0H26V206C26 228 11 214 5 161Z")
    p = join(
        entry, box(26, -103, 117, 84), box(-18, -135, 172, -101), cut(oval(178, 132, 119, 143), oval(158, 132, 48, 104))
    )
    hump = draw("M76 193C112 313 246 294 246 190V0H158V182C158 250 115 222 99 164Z")
    exit_stroke = draw("M290 42H378C378 -1 414 44 421 100L448 92C431 -6 327 -49 290 11Z")
    m = join(entry, hump, place(hump, x=132), exit_stroke)
    f = join(
        draw(
            "M-8 -74C61 -161 76 -67 78 77L81 255C83 386 132 449 215 449C267 449 302 420 302 380C302 313 199 308 199 374C199 392 208 404 220 410C184 418 175 367 175 280L172 131C170 -35 128 -148 36 -148C-16 -148 -52 -125 -52 -85C-52 -15 46 -19 46 -79C46 -98 38 -108 27 -115Z"
        ),
        box(15, 217, 248, 262),
    )
    r = join(
        entry,
        draw(
            "M86 157C111 265 179 304 227 259C279 207 213 123 163 173C151 185 150 201 156 215C135 201 119 166 115 113Z"
        ),
    )
    s = draw(
        "M38 62C58 48 58 30 49 24C91 -9 176 45 99 95L37 133C-63 209 68 326 174 258C242 209 170 142 135 194C129 204 128 218 138 235C92 267 31 217 92 181L157 141C276 66 141 -59 19 4C-51 41 -9 97 38 62Z"
    )
    z = draw(
        "M-2 175L5 264H216L211 228L63 71C110 71 157 10 175 97L207 97C202 -99 48 88 19 -3H-14V33L147 204C103 196 47 251 31 175Z"
    )
    for i, (name, w, piece) in enumerate(
        [
            ("Piano", 325, p),
            ("Mezzo", 459, m),
            ("Forte", 311, f),
            ("Rinforzando", 273, r),
            ("Sforzando", 235, s),
            ("Z", 248, z),
        ]
    ):
        yield 0xE520 + i, "dynamic" + name, w, piece.transform(1, 0, 0.29, 1, 0, 0)
    t = join(draw("M62 358L152 411V77C152 19 203 60 214 117L248 106C222 -36 62 -34 62 57Z"), box(10, 221, 216, 263))
    yield 0xE566, "ornamentTrill", 536, join(t, place(r, x=262)).transform(1, 0, 0.23, 1, 0, 0)


def signs():
    arm = draw("M0 500C100 655 -97 819 55 1000L64 993C-39 824 161 646 16 500Z")
    yield 0xE000, "brace", 67, place(join(arm, place(arm, y=1000, sy=-1)), x=7, sx=0.84)
    scroll = draw(
        "M0 0C-106 61 -134 104 -134 187C-134 339 101 344 101 220C101 129 -43 155 -7 242C-71 261 -123 169 0 107L106 51V-54Z"
    )
    yield (
        0xE047,
        "segno",
        552,
        join(
            place(scroll, 223, 307),
            place(scroll, 329, 307, -1, -1),
            draw("M37 -26L462 699L512 670L87 -55Z"),
            oval(63, 192, 51),
            oval(489, 422, 51),
        ),
    )
    yield (
        0xE048,
        "coda",
        824,
        join(cut(oval(412, 333, 313, 331), oval(412, 333, 179, 282)), box(0, 308, 824, 358), box(387, -95, 437, 760)),
    )
    yield 0xE4A0, "articAccentAbove", 333, draw("M0 44L216 117L0 190L13 235L333 135V99L13 0Z")
    yield 0xE4A2, "articStaccatoAbove", 94, oval(47, 47, 47)
    yield 0xE4A4, "articTenutoAbove", 313, box(0, 0, 313, 51)
    yield 0xE4AC, "articMarcatoAbove", 258, draw("M0 0L112 248H146L258 0H164L91 158L40 0Z")
    arch = draw("M0 0C73 427 517 427 590 0H548C469 289 121 289 42 0Z")
    yield 0xE4C0, "fermataAbove", 590, join(arch, oval(295, 55, 55))
    turn = draw(
        "M0 83C0 210 139 220 244 166L411 67C522 10 552 119 489 126C508 71 411 53 411 121C411 200 567 194 567 90C567 -37 428 -47 323 7L156 106C45 163 15 54 78 47C59 102 156 120 156 52C156 -27 0 -21 0 83Z"
    )
    yield 0xE567, "ornamentTurn", 567, turn
    zig = draw("M0 44L129 181L267 71L380 181L514 71L599 159L624 130L499 0L359 107L246 0L110 107L25 18Z")
    yield 0xE56C, "ornamentShortTrill", 624, zig
    yield 0xE56D, "ornamentMordent", 624, join(zig, box(295, -91, 331, 282))
    slash = draw("M0 -250L267 250H400L133 -250Z")
    for i in range(2):
        w = 485 + i * 209
        yield (
            0xE500 + i,
            ["repeat1Bar", "repeat2Bars"][i],
            w,
            join(oval(60, 125, 56), oval(w - 60, -125, 56), *(place(slash, x=42 + k * 209) for k in range(i + 1))),
        )
    yield 0xE610, "stringsDownBow", 322, draw("M0 0V337H322V0H277V232H45V0Z")
    yield 0xE612, "stringsUpBow", 313, draw("M0 354H100L176 111L265 354H313L179 0H128Z")


def glyphs():
    digits = list(figures())
    yield from digits
    yield from clefs(digits[8][3])
    yield from accidentals()
    yield from rhythm()
    yield from shapes()
    yield from letters()
    yield from signs()
