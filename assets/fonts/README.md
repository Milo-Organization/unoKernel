# The fonts of the library

These files are made by `tools/make-fonts.py`, and the library includes them. Only `letters.bin` is different: `tools/make-letters.py` makes it, the kernel loads it when it starts, and all programs read the same copy.

| File | Made from |
| --- | --- |
| `sans-regular.bin` | Google Sans Flex: weight 400, optical size 18, roundness 100 |
| `sans-medium.bin` | Google Sans Flex: weight 500, optical size 18, roundness 100 |
| `sans-bold.bin` | Google Sans Flex: weight 700, optical size 32, roundness 100 |
| `mono-regular.bin` | JetBrains Mono Regular |
| `mono-bold.bin` | JetBrains Mono Bold |
| `letters.bin` | Everything that the others lack, about 35,000 characters: |
| | Google Sans Flex: letters with accents, such as those of Polish, Turkish and Vietnamese |
| | Roboto Regular, Medium and Bold: Greek and Cyrillic, and rare letters with accents |
| | JetBrains Mono Regular and Bold: the same for text where all characters are equally wide |
| | Noto Sans CJK SC Regular: Chinese, Japanese and Korean |
| | Noto Sans Hebrew, Arabic, Thai UI, Armenian and Georgian, Regular |
| | Noto Sans Symbols and Symbols 2, Regular: signs |

They are changed versions of these fonts: fixed instances of the variable one,
only a part of the characters, outlines on a grid of 1000 units without
hinting and ligatures, only some of the kerning, and another file format.

- Copyright 2015 Google LLC. All Rights Reserved.
- Copyright 2020 The JetBrains Mono Project Authors (https://github.com/JetBrains/JetBrainsMono)
- Noto Sans CJK, Copyright 2014, 2015 Adobe Systems Incorporated (http://www.adobe.com/)
- Noto Sans Hebrew, Copyright 2022 The Noto Project Authors (https://github.com/notofonts/hebrew)
- Noto Sans Symbols 2, Copyright 2022 The Noto Project Authors (https://github.com/notofonts/symbols)
- Noto Sans Arabic, Copyright 2015-2020 Google LLC. All Rights Reserved.
- Noto Sans Armenian, Copyright 2016 Google Inc. All Rights Reserved.
- Noto Sans Symbols, Copyright 2013 Google Inc. All Rights Reserved.
- Noto Sans Thai UI and Noto Sans Georgian, Copyright 2012 Google Inc. All Rights Reserved.

These fonts are licensed under the SIL Open Font License, Version 1.1, and so are
these files. The license is in [OFL.txt](OFL.txt).

The letters from Roboto in `letters.bin` are under the Apache License 2.0 instead, as
is unoKernel itself. Copyright 2011 Google Inc. All Rights Reserved.

## Making them again

The command also makes the icons in `../icons`:

```
python tools/make-fonts.py --sans GoogleSansFlex.ttf --mono JetBrainsMono-Regular.ttf --mono-bold JetBrainsMono-Bold.ttf --drawables folder/with/the/ms_xml/files
```

This makes `letters.bin` from a folder with the fonts above:

```
python tools/make-letters.py folder/with/the/fonts
```
