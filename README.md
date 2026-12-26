# PadVoid

![PadVoid logo](assets/icon_128.png)

A controller tester, device manager and input viewer for Windows 11, written in Rust. A Linux backend is
included.

Made by VANDAV0ID and Claude. Idea, wishes, feedback and logo: VANDAV0ID. Program code: Claude, the AI made by
Anthropic.

**[Download PadVoid](../../releases/latest)** for Windows, or watch the feature video on the same page.

![The Live tab with a controller, polling rate and triggers](docs/live.jpg)

| | |
| --- | --- |
| ![Smash mode](docs/smash.jpg) | ![Reaction test](docs/reaction.jpg) |
| ![28 controller layouts](docs/layouts.jpg) | ![Stick gates and notches](docs/gates.jpg) |

## Start it

Download `padvoid-pc.exe` from the [latest release](../../releases/latest) and open it. It needs no installation. The
program is not signed, so Windows may show a warning the first time.

You can also build it with a current stable Rust toolchain (1.95 or newer):

```powershell
cargo run --release
```

`--demo` opens the window with simulated controllers, so you can look around without one connected.

| Command | Result |
| --- | --- |
| `padvoid-pc` | Opens the window |
| `padvoid-pc --viewer` | Opens only the input viewer |
| `padvoid-pc --list report.txt` | Writes all controllers to a text file |
| `padvoid-pc --list \| Out-Host` | Prints them in PowerShell |
| `padvoid-pc --tab latency` | Starts on `live`, `sticks`, `smash`, `latency`, `device`, `reaction`, `settings` or a settings page such as `special-themes` or `feedback` |

## What it shows

**Live**, from top to bottom: a controller drawing that follows your input with polling rate and trigger travel,
both sticks with their gate, deadzone and the outline of the furthest tilt in every direction, presses and
clicks per second and per minute for each button, gyroscope, vibration with separate strength for both motors,
and a list of functions to test on your model. The layout menu is below the drawing.

**Sticks**: circle error, asymmetry, center error, shortest and longest reach with their angle, resolution in
bits, data rate, and checks for snapping, inner deadzone, center skip, low resolution and short range. A table
lists the furthest tilt in 16 directions. The ring test shows if half tilt is even in all directions.

**Smash**: see below.

**Latency**: see below.

**Reaction test**: see below. It has its own button at the bottom left.

**Device**: controller type, input method, connection, vendor and product ID, driver, serial number, device
ID, USB port, the last raw report, lab data and a lookup in public databases.

Stick angles start at 0° on the right and run counterclockwise, so 90° is up.

### Controller layouts

PadVoid picks a layout by itself, and uses the Xbox one for controllers it does not know. You can choose
another one in the menu below the drawing. Xbox comes first, and the others follow by how common they
probably are on PC. That order is an estimate from published Steam figures.

| Group | Layouts |
| --- | --- |
| Xbox | Xbox Series / One, Xbox 360, Xbox Elite Series 2 |
| PlayStation | PS5 DualSense, PS5 DualSense Edge, PS4 DualShock 4, PS2 / PS3 DualShock |
| Valve | Steam Deck, Steam Controller (2015), Steam Controller (2026) |
| Nintendo | Switch Pro Controller, Joy-Con pair, GameCube, SNES, Nintendo 64, NES |
| Other gamepads | Logitech F310 / F710, 8BitDo Ultimate 2C, 8BitDo SN30 Pro, Flydigi Vader 5 Pro, Mega Drive / Genesis |
| Fighting games | Fightstick, Leverless (Snack Box Micro) |
| Smash boxes | B0XX / Frame1, Granola Plateau, Cubstraption |
| Driving and flying | Racing wheel, flight stick |

The choice is remembered per controller model.

- "Set buttons" asks for one button after the other. Use it if the drawing lights up the wrong button, for
  example with an adapter that only numbers its buttons.
- Box controllers do not send their buttons. They send a stick position, and PadVoid works out which buttons
  lead to it. Buttons without an effect of their own, such as a modifier held alone, stay dark.
- "Smash" and "Fighting games" switch the labels to the mode that your box controller is in.

### Stick gates and deadzones

Both sticks show the shape that surrounds the real stick: circle, circle with eight notches, GameCube octagon,
Nintendo 64 octagon, square, rounded square or diamond. "Automatic" knows the GameCube and Nintendo 64
controllers by their type. For others it looks at the outline once you have rolled the stick around the edge,
and shows a circle until then. A mark lights up when the stick rests in a notch.

The deadzone can be round or square with a size of your choice. "Automatic" shows the range that the
controller itself hides around the center, and the square deadzone of Melee for GameCube controllers.

### USB port

The Device tab names the port, connector, speed, highest possible polling rate, power, host controller, hubs in
between and other devices on the same hub. A warning appears there and at the top of the window in these cases:

- The controller runs through several hubs, or through one without its own power supply. A single hub with its
  own power supply only gets a note on the Device tab.
- The port reports an error or gives too little power.
- The connection runs at only 1.5 Mbit/s.
- The controller was lost at least twice within 10 minutes.

### How to read the numbers

- **Polling rate** is an average over 5 seconds of input. Pauses longer than 0.1 seconds are left out. An Xbox-style (XInput)
  controller often sends a report only when something changes, so it is measured while you move a stick.
  PadVoid reads these controllers every 0.5 ms, so jitter below about 0.2 ms can come from the measurement.
- **Signal voltage** is calculated from the position. Controllers never send real voltages. PadVoid assumes a
  3.3 V supply, which you can change.
- **Resolution** is the number of different positions the controller reports. It needs slow movement through
  the whole range.
- **Data rate** is the resolution of both axes multiplied by the polling rate. It is the information in the
  stick or trigger values, not the full traffic of the connection.
- **Gyroscope** works with DualSense, DualSense Edge and DualShock 4. XInput does not pass on motion data.

## Melee and Project+

The Smash tab shows what the game makes of your inputs:

| Card | Shows |
| --- | --- |
| Stick zones | Position in the game's units with dash, tap jump, fast fall, deadzone and shield drop range |
| Wavedash | Time between jump and air dodge in frames, angle, length and the chance to be frame perfect |
| Short hop | How long you held jump, and if that is short enough for your character |
| Last second, frame by frame | Stick and buttons on a 60 frame scale |
| Dash back | Time the stick spends in the tilt zone, and how often the dash works without UCF |
| Snapback | How far the stick swings past the center after you let go |
| Full tilt and inputs | If all four directions reach 1.0, and inputs per minute |

PadVoid does not know at which moment the game reads the controller, so it gives a chance instead of a plain
yes or no when the timing is close. The zones are those of Melee. None are published for Project+, so that mode
shows units only, and you set the jump squat of your character by hand.

The two Smash themes under Settings, Special themes, are for fun only. The humor in them can be switched off.

### GameCube adapter

PadVoid can read the official GameCube adapter, or one in "Wii U" mode, if it uses the WinUSB driver that Slippi
and Dolphin need as well. Click "Read" in the list on the left. Only one program can use the adapter at a time,
so click "Free the adapter" before you start the game. This part has been tested with simulated data only,
not with a real adapter.

## Reaction test

| Kind | You do |
| --- | --- |
| Any button | Press anything as soon as the light comes on |
| Right button | Press the button that is shown |
| Stick | Flick a stick in the direction of the arrow |

A run has 5, 10 or 20 rounds with random waiting times. A press before the light, or within 100 ms after it, is a
guess and repeats the round, just like a wrong button. You see every round, average, spread and
your best results. The clock starts when PadVoid has drawn the light and stops with the time stamp of the
controller's report. The delays of the screen and the controller are part of the result, so compare results
from the same screen.

## Latency tests

Software cannot see the moment your thumb moves, so no program can measure the full delay by itself.

| Test | Measures | Leaves out |
| --- | --- | --- |
| Stick delay by sound | The microphone hears the stick hit its rim. PadVoid measures how much later full tilt arrives, compared with a button press. | The delay that stick and button share |
| Center to edge | First movement to 99% tilt. Smoothing in the controller makes it longer. | Everything before the first report |
| Compare two controllers | Which of two controllers reaches the PC first | The absolute delay of either one |
| Wait for the next report | How long an input waits in the controller, calculated from the polling rate | Time inside the controller, radio, USB and Windows |
| PadVoid display delay | Report reaching PadVoid until the frame is drawn | Graphics card and monitor |
| Reaction test | Flash to press, including your reaction time and the monitor | Nothing, but it cannot separate the parts |
| Camera test | The whole chain, if you film your thumb and the box in slow motion | Nothing; precision depends on the camera's frame rate |

Sound is analyzed live. It is not stored or sent.

## Input viewer for OBS

The viewer is a separate window that shows only your controller on a plain green background.

1. Click "Input viewer" or press Ctrl+Shift+F6.
2. In OBS, add a Window Capture and choose "PadVoid Viewer". If the picture stays black, set the capture
   method to "Windows 10 (1903 and up)".
3. Add a Chroma Key filter to that source.

Stick values, clicks per second of the button you click the most, and inputs per minute can each be switched on
or off under Settings, Input viewer. Background, colors, layout, line width, large sticks and the title bar are
there too. The viewer closes together with PadVoid. Minimizing PadVoid does not affect it.

## Hotkeys

They work while a game or another program is in front, and while PadVoid is minimized.

| Default | Action |
| --- | --- |
| Ctrl+Shift+F6 | Open or close the input viewer |
| Ctrl+Shift+F7 | Select the next controller |
| Ctrl+Shift+F8 | Reset readings |
| Ctrl+Shift+F9 | Show or hide PadVoid |
| Ctrl+Shift+F10 | Disconnect the selected controller |

Each action can also have a combination of controller buttons that you hold together. The game still
receives those buttons. If another program already uses a combination, the settings page says so.

## Settings

Looks (themes, main and accent color with HSV and RGB sliders, color cycle, corners, sizes), parts (every card
and reading can be switched off), function, hotkeys, input viewer and online data. They are stored in
`%APPDATA%\PadVoid\settings.json`.

Special themes have their own page: Winter, Spring, Summer, Autumn, New Year, Valentine's Day, St. Patrick's Day,
Easter, Midsummer, Halloween, Christmas, Melee, Project+ and Norge. Seasons and holidays can follow the calendar. They cover your own colors
without changing them, and the decorations and the humor can be switched off.

![The Melee theme](docs/melee.jpg)

## Online data

| Source | Used for | When |
| --- | --- | --- |
| [gamepadla.com](https://gamepadla.com) | Lab latency, stick tests and specifications of your model | Automatically, at most once a week per model |
| [gamepadcontroller.com](https://gamepadcontroller.com) | Which functions to test on your model | Automatically, at most once a month. A built-in list is used if this is off or fails. |
| USB ID Repository, SDL, Wikipedia | Registered maker, known names, background | Only when you click "Look up online" |

Both websites can be switched off under Settings, Online data. They see your internet address and the name
PadVoid. The address of a Gamepadla page contains the model name. Your controller's ID, serial number and
Bluetooth address are never sent. Downloads are kept in `%LOCALAPPDATA%\PadVoid\cache`.

The databases are [usb.ids](https://github.com/systemd/systemd/blob/main/hwdb.d/usb.ids) (systemd's copy), the
[SDL controller list](https://github.com/libsdl-org/SDL/blob/main/src/joystick/controller_list.h),
[SDL_GameControllerDB](https://github.com/mdqinc/SDL_GameControllerDB) and Wikipedia (CC BY-SA). An ID says who
registered it, not always who built the controller. Many third-party and homemade controllers reuse the ID of
a known one.

## Disconnecting

| Connection | What happens |
| --- | --- |
| Bluetooth | The connection is closed. The pairing stays. |
| Xbox wireless adapter | The controller is asked to turn off. |
| USB | Software cannot unplug a cable. Windows can disable the device, after an administrator prompt. It stays off until you enable it in PadVoid or restart the PC. |

The part that runs as administrator only accepts devices that are controllers and refuses anything that
carries a keyboard or mouse.

## Bluetooth PlayStation controllers

They start in a basic mode without battery, motion and touch. "Turn on full reports" switches them over.
Some games may then not read the controller until you reconnect it, so PadVoid never does this on its own.

## Linux

`src/backend/linux.rs` reads controllers through evdev and disconnects Bluetooth through `bluetoothctl`. It
passes the compiler's checks for Linux but has not been run on a Linux PC yet. Keyboard hotkeys, the
microphone test, vibration, disabling USB controllers and full PlayStation reports are not implemented there.
You need read access to `/dev/input/event*`, which desktop sessions normally have.

To support another platform, implement the `Backend` trait in `src/backend/mod.rs`. Four methods are required
(`name`, `fingerprint`, `scan`, `open`); the rest are optional.

## Feedback

Any issues and ideas are greatly appreciated. Contact VANDAV0ID (VTninja) on Discord: vtpb

## License

The code is under the [MIT license](LICENSE). The PadVoid logo is VANDAV0ID's own picture and is not part of that license.
PadVoid is not connected to Nintendo, Sony, Microsoft, Valve or any other maker of the controllers it shows.

## Tests

```powershell
cargo test
```

The end-to-end tests create virtual controllers and need the
[ViGEmBus](https://github.com/nefarius/ViGEmBus) driver. They also use the internet:

```powershell
cargo test --test virtual_pads -- --ignored
```

Set the environment variable `PADVOID_HOME` to a folder to keep settings and downloads there instead.
