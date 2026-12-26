# The icons of the library

`icons.bin` and `icons.rs` are made by `tools/make-fonts.py`.

Most icons are Material Symbols Rounded by Google, licensed under the
[Apache License 2.0](https://www.apache.org/licenses/LICENSE-2.0). They were
taken from Android vector drawables and changed into another format: quadratic
curves on a grid of 960.

These are drawn by the script itself, to match the others: terminal, folder,
file, save, copy, power, wifi (all of them), ethernet, battery (all of them),
volume (all of them), minimize, maximize, restore, memory, speed, log_out,
arrow_up, arrow_down, music_note, menu, bell (all of them), do_not_disturb,
airplane, bluetooth, headset, usb, globe, person, backspace, calculate and paw.

The ones for the status of the device are bold and solid, like on a new Android
phone. So are the signs in `programs/src/graphics/status_icons.rs`.
