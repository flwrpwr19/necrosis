The shaping tests use a subset of [Noto Sans Hebrew](https://github.com/google/fonts/tree/main/ofl/notosanshebrew) under the [SIL Open Font License](OFL.txt). The upstream TTF blob is `f31f73b8be8086692ff0156544f80975640e5a42`. The subset retains ASCII and Hebrew for the Latin and right-to-left tests.

```sh
pyftsubset 'NotoSansHebrew[wdth,wght].ttf' --unicodes=U+0020-007E,U+0590-05FF --output-file=noto-sans-hebrew-subset.ttf
```

`necrosis-color-fixture.ttf` is an original fixture with one monochrome glyph, one COLR v0 glyph with two palette layers, and one PNG glyph in an sbix strike. Regenerate it with `python3 build-color-fixture.py` from this directory with fontTools installed.
