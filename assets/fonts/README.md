# The fonts of the library

These files are made by `tools/make-fonts.py`, and the library includes them.

| File | Made from |
| --- | --- |
| `sans-regular.bin` | Google Sans Flex: weight 400, optical size 18, roundness 100 |
| `sans-medium.bin` | Google Sans Flex: weight 500, optical size 18, roundness 100 |
| `sans-bold.bin` | Google Sans Flex: weight 700, optical size 32, roundness 100 |
| `mono-regular.bin` | JetBrains Mono Regular |
| `mono-bold.bin` | JetBrains Mono Bold |

They are changed versions of these fonts: fixed instances of the variable one,
only a part of the characters, outlines on a grid of 1000 units without
hinting and ligatures, only some of the kerning, and another file format.

- Copyright 2015 Google LLC. All Rights Reserved.
- Copyright 2020 The JetBrains Mono Project Authors (https://github.com/JetBrains/JetBrainsMono)

Both fonts are licensed under the SIL Open Font License, Version 1.1, and so are
these files. The license is in [OFL.txt](OFL.txt).

## Making them again

The command also makes the icons in `../icons`:

```
python tools/make-fonts.py --sans GoogleSansFlex.ttf --mono JetBrainsMono-Regular.ttf --mono-bold JetBrainsMono-Bold.ttf --drawables folder/with/the/ms_xml/files
```
