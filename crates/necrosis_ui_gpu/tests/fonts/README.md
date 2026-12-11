The shaping tests use a subset of [Noto Sans Hebrew](https://github.com/google/fonts/tree/main/ofl/notosanshebrew) under the [SIL Open Font License](OFL.txt). The upstream TTF blob is `f31f73b8be8086692ff0156544f80975640e5a42`. The subset retains ASCII and Hebrew for the Latin and right-to-left tests.

```sh
pyftsubset 'NotoSansHebrew[wdth,wght].ttf' --unicodes=U+0020-007E,U+0590-05FF --output-file=noto-sans-hebrew-subset.ttf
```

`necrosis-color-fixture.ttf` is an original fixture with one monochrome glyph, one COLR v0 glyph with two palette layers, and one PNG glyph in an sbix strike. Regenerate it with `python3 build-color-fixture.py` from this directory with fontTools installed.

The script snapshots also use subsets of [Noto Sans CJK JP](https://github.com/notofonts/noto-cjk/blob/main/Sans/OTF/Japanese/NotoSansCJKjp-Regular.otf) ([license](OFL-cjk.txt), source blob `f56224957fb13a81b4c14bac34f2f058a017f9fb`) and [Noto Color Emoji](https://github.com/googlefonts/noto-emoji/blob/main/2D/fonts/NotoColorEmoji.ttf) ([license](OFL-emoji.txt), source blob `e605743d05f261634f0b3f68a439d9b557d8f335`). The emoji subset retains the color bitmaps and the ZWJ substitution used by the snapshot.

```sh
pyftsubset NotoSansCJKjp-Regular.otf --text='日本語かな。' --output-file=noto-sans-cjk-jp-subset.otf
pyftsubset NotoColorEmoji.ttf --unicodes=200D,1F469,1F4BB,1F600 --output-file=noto-color-emoji-subset.ttf
```

To regenerate the shaping snapshots from the workspace root, run `NECROSIS_UPDATE_TEXT_GOLDENS=1 cargo test --locked -p necrosis_ui_gpu --test shaping_goldens`. Run without the environment variable to compare against the checked-in snapshots.
