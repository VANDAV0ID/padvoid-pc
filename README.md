# PadVoid

![PadVoid logo](assets/icon_128.png)

A controller, keyboard and mouse tester, device manager, input viewer and training room for Windows 11, written in
Rust. A Linux backend is included. It speaks 14 languages and starts in English.

Made by VANDAV0ID and Claude. Idea, wishes, feedback and logo: VANDAV0ID. Program code: Claude, the AI made by
Anthropic.

**[Download PadVoid](../../releases/latest)** for Windows. A [video of the first features](../../releases/tag/v0.4.0) is on the page of version 0.4.0.

![The Live tab with a controller, polling rate and triggers](docs/live.jpg)

| | |
| --- | --- |
| ![Smash mode](docs/smash.jpg) | ![Reaction test](docs/reaction.jpg) |
| ![29 controller layouts](docs/layouts.jpg) | ![Stick gates and notches](docs/gates.jpg) |
| ![Buttons and wheel of a mouse](docs/mouse.jpg) | ![Depth of a Hall effect key](docs/keyboard.jpg) |
| ![Controller mods sorted by difficulty](docs/mods.jpg) | ![The language page](docs/language.jpg) |
| ![Speedrunning Tech with Super Mario 64](docs/tech.jpg) | ![The gyro tab](docs/gyro.jpg) |
| ![The viewer for keyboard and mouse](docs/kbm.jpg) | ![Practice for six Smash games](docs/practice.jpg) |

## Start it

Download `padvoid-pc.exe` from the [latest release](../../releases/latest) and open it. It needs no installation. The
program is not signed, so Windows may show a warning the first time.

You can also build it with a current stable Rust toolchain (1.95 or newer):

```powershell
cargo run --release
```

`--demo` opens the window with simulated controllers, a simulated keyboard and a simulated mouse, so you can look around without any
connected.

| Command | Result |
| --- | --- |
| `padvoid-pc` | Opens the window |
| `padvoid-pc --viewer` | Opens only the input viewer |
| `padvoid-pc --kbm-viewer` | Opens only the viewer for keyboard and mouse |
| `padvoid-pc --version` | Prints the version |
| `padvoid-pc --list report.txt` | Writes all controllers to a text file |
| `padvoid-pc --list \| Out-Host` | Prints them in PowerShell |
| `padvoid-pc --tab latency` | Starts on `live`, `gyro`, `sticks`, `latency`, `device`, `smash`, `practice`, `frames`, `speedrun`, `tech`, `mario64`, `ocarina`, `kart`, `kart-world`, `lego`, `keyboard`, `hall`, `mouse`, `mods`, `reaction`, `settings` or a settings page such as `special-themes` or `language` |

### Updates

PadVoid asks GitHub for a newer version when it starts, at most every six hours. It downloads the new program file from this
page, compares its size and SHA-256 checksum with the ones that GitHub states, and starts it once to see if it runs on your
PC. Only then does it take the place of the old file, and only when you close PadVoid. Your settings stay as they are, and if
a step fails, the old version stays. "Restart and update" under Settings, About does it at once.

You can turn off the automatic installation, or the whole check, in the same place. On Linux, PadVoid only tells you about a
new version. Versions before 0.8.0 cannot do this yet, so download that one by hand.

## What it shows

**Live**, from top to bottom: a controller drawing that follows your input with polling rate and trigger travel,
both sticks with their gate, deadzone and the outline of the furthest tilt in every direction, presses and
clicks per second and per minute for each button, gyroscope, vibration with separate strength for both motors,
and a list of functions to test on your model. The layout menu is below the drawing.

**Gyro**, for controllers with motion sensors: see below.

**Sticks**: circle error, asymmetry, center error, shortest and longest reach with their angle, resolution in
bits, data rate, and checks for snapping, inner deadzone, center skip, low resolution and short range. A table
lists the furthest tilt in 16 directions. The snapback viewer and the ring test are below.

**Latency**: see below.

**Device**: controller type, input method, connection, vendor and product ID, driver, serial number, device
ID, USB port, the last raw report, lab data and a lookup in public databases.

**Smash, Speedrunning, Speedrunning Tech, Keyboard, Mouse, Reaction test and Mods** have their own buttons at the bottom left. See below.

Stick angles start at 0° on the right and run counterclockwise, so 90° is up.

### Gyro

| Card | Shows |
| --- | --- |
| Position | A drawn controller that turns like yours, with pitch, yaw and roll in degrees |
| Speed of turning | The last five seconds of all three directions |
| Quality | Reports per second, fastest turn, strongest shake, and drift and noise once the controller lies still |
| Spirit level | Which way gravity pulls, and how far the controller is tilted |
| Full turn test | Turn the controller once around next to a book. PadVoid says how many percent the sensor reads too much or too little. |
| Aiming with the gyro | Ten dots to aim at, with your time per dot and how straight the way was |

### Snapback viewer

Push a stick to its edge and let it snap back. The viewer draws the last releases over time and as a path through the
center, and shows the largest swing to the other side, how long it takes to come to rest and how often the stick
crossed the center. The best and the worst direction are listed too. The line for Melee is the deadzone of that game.

### Ring test

Put a small ring around the stick, so that it stops early, and roll it both ways for three rounds. PadVoid compares the
tilt in all directions and tells you what is unusual, and what can cause it: a dent or a bump at one angle, a circle that sits
off center, an oval, diagonals that read more or less than straight directions, different results for each turning
direction, or no ring at all.

### Quiet remarks

If a result is out of the ordinary, a small mark appears next to the name of the device, for example "2 things to look at". A
click shows what was measured, what it can mean and what you can do. Nothing pops up. Examples are a stick that does not rest in
the center, strong snapback, a trigger that stops early, a button that clicks twice or stays down, uneven
reports, a lost connection and a nearly empty battery. They can be switched off under Settings, Parts.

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
| Other gamepads | Logitech F310 / F710, 8BitDo Ultimate 2C, 8BitDo SN30 Pro, Flydigi Vader 5 Pro, GC Ultimate, Mega Drive / Genesis |
| Fighting games | Fightstick, Leverless (Snack Box Micro) |
| Smash boxes | B0XX / Frame1, Granola Plateau, Cubstraption |
| Driving and flying | Racing wheel, flight stick |
| Compact | Outline pad, solid pad, arrows and letters, GameCube (one row, block, in lines), N64 (wide, block, one row, in lines), NES, SNES and Classic Controller in lines |

The compact ones are made for streams and small corners of the screen. They show only what a viewer needs: large
buttons in their real arrangement, the sticks with their gate, and triggers that fill up. The viewer window takes the
shape of the layout that you choose. Button colors that the chroma key of OBS would remove become paler or change to
blue, and "Dark buttons in compact layouts" gives them a dark filling for bright games.

![The thirteen compact layouts](docs/compact.jpg)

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

The Device tab, and the USB port views of Keyboard and Mouse, name the port, connector, speed, highest possible polling rate, power, host controller, hubs in
between and other devices on the same hub. A warning appears there and at the top of the window in these cases:

- The device runs through several hubs, or through one without its own power supply. A single hub with its
  own power supply only gets a note on the Device tab.
- The port reports an error or gives too little power.
- The connection runs at only 1.5 Mbit/s.
- The device was lost at least twice within 10 minutes.

After you move it to another port, the old warning goes away at once and the new port is checked.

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
- **Gyroscope** works with DualSense, DualSense Edge, DualShock 4 and controllers in SInput mode. XInput does not pass on motion data.

## Smash

Smash has its own button next to Speedrunning, and covers Smash 64, Melee, Brawl, Project+, Smash 4 and Ultimate. The page has three parts: measurements, practice and frame data. The measurements show what the game makes of
your inputs:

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
yes or no when the timing is close. Smash 64 and Melee have published stick zones. The other games have none, so they
show units only, and their drills judge the stick with the zones of Melee. The cards depend on the game: Smash 4, for
example, shows the perfect pivot instead of the wavedash. The jump squat comes from the character that you choose.

### Practice

Every drill runs like a small match and judges each input in whole frames.

| Game | Characters | Drills |
| --- | --- | --- |
| Smash 64 | 12 | Z-Cancel, Pivot, Short Hop, Shield Drop, Double Jump Cancel (Ness, Yoshi) |
| Melee | 26 | JC Grab, Shield Drop, Multishine and Waveshine (Fox, Falco) |
| Brawl | 39 | DACUS, Glide Toss, Boost Grab, Momentum Cancel, Perfect Shield, RAR, B-Reverse, Turnaround-B, Wavebounce, B-Tech, Shield Drop |
| Project+ | 42 | JC Grab, Shield Drop, RAR, B-Reverse, Turnaround-B, Wavebounce, B-Tech, DACUS, Multishine (Fox, Falco, Wolf, Lucas, Ness), Waveshine (Fox, Falco, Wolf) |
| Smash 4 | 58 | Perfect Pivot, Fox-Trot, Extended Dash Dance, Perfect Shield, DITCIT, RAR, B-Reverse, Turnaround-B, Wavebounce, B-Tech, Shield Drop |
| Ultimate | 89 | Parry, Short Hop, Short Hop Attack, Attack Cancel, Slingshot, Boost Grab, RAR, B-Reverse, Turnaround-B, Wavebounce, B-Tech, Electric Wind God Fist (Kazuya) |

- The shield drop drill draws the gate, the range that drops and the path of your last tries. It says if you let go of the
  rim, went too far into a spot dodge or moved too slowly, and counts left and right apart.
- Shield drops follow UCF 0.84 for Melee, or the unchanged game if you choose that. Project+ has its own shield drop
  range, which works like the one of UCF.
- "B-Tech" is not a fixed name in the community. Here it means the mix of the three special techniques.
- Windows without a published number, such as those for the RAR, are PadVoid's own training values. The drill says so.

### Frame data

Melee has 26 characters with first and last active frame, total, landing lag, L-cancel and auto cancel. You can search
all characters at once. The numbers come from [meleeframedata.com](https://meleeframedata.com), as collected by
[FightCore](https://www.fightcore.gg). [Melee Library](https://www.meleelibrary.com) is linked for guides. Project+ shows
jump squats, grabs and dash attacks, read from the files of the game by [rukaidata.com](https://rukaidata.com/P+/). For the
other games there are jump squats, dashes, running speeds and jump heights from the tables of
[SmashWiki](https://www.ssbwiki.com).

### GameCube adapter

PadVoid can read the official GameCube adapter, or one in "Wii U" mode, if it uses the WinUSB driver that Slippi
and Dolphin need as well. Click "Read" in the list on the left. Only one program can use the adapter at a time,
so click "Free the adapter" before you start the game. This part has been tested with simulated data only,
not with a real adapter.

### GC Ultimate and Slippi mode

| Mode | Hold while you plug it in | In PadVoid |
| --- | --- | --- |
| Slippi | Y | Appears under "GameCube adapters" at 1000 Hz. Windows shows no controller in this mode. |
| SInput | B | All buttons, analog triggers, motion and vibration, 1000 Hz over USB |
| XInput | X | Like an Xbox controller |

Other controllers with a Slippi mode and other controllers with SInput firmware are read in the same way. The formats come from the
published firmware. They have not been tried with a real GC Ultimate.

## Speedrunning

- **Getting started**: eight steps from choosing a game to submitting a run, and a checklist before every attempt
- **Exact times**: measures a run from the frames of its video, takes out loading screens and reads YouTube's "Copy
  debug info". A table lists how often consoles draw a picture.
- **Glossary**: terms with a search
- **Tools**: links to the sites and programs that most runners use, such as LiveSplit, LosslessCut and Discord

## Speedrunning Tech

Live models of the games that react to your controller frame by frame and judge every try.

| Game | You practice |
| --- | --- |
| Super Mario 64 | BLJ on stairs, speedkick, first-frame wall kick and side flip, each with a guide and the frames of your last attempt, and a free run for long jumps, dives, rollouts and more |
| Ocarina of Time | ESS position, HESS double chu and the extended superslide, with a table of movement speeds |
| Mario Kart Wii | Soft drift with your stick in the 15 steps that the game reads, the charge of blue and orange sparks for karts and bikes, and the mini-turbo |
| Mario Kart World | Soft drift with your stick and a limit that you can set yourself |
| LEGO Star Wars | Chain jump, buffered jump, double jump, lunge and slam for The Complete Saga |

- The numbers for Super Mario 64 and Ocarina of Time come from their decompiled code, those for Mario Kart Wii from
  open recreations of its physics.
- Nobody has published the drift numbers of Mario Kart World. Its limit is an estimate that you can change.
- The stairs for the BLJ are made up, so that a chain grows from every landing. How long the end of a turn lasts in Super
  Mario 64 is an estimate too.
- These are models for practice, not the games. They run at the speed of the real consoles.

## Keyboard

It has its own page, apart from the controllers. PadVoid reads keys only while this page is open and the window is in
front, and saves none of them.

| Part | Shows |
| --- | --- |
| Keys | A picture of your keyboard with every key you tested, keys held at once, clicks per second and per minute, and double presses from worn contacts |
| Speed & latency | Polling rate that the keyboard asks for and the measured one, the wait for the next report, PadVoid's own delay, a comparison with a controller, and a camera test |
| Hall effect | Depth of the key, where it starts to work and stops, rapid trigger, and whether every key reaches the bottom |
| Gaming | What happens with opposite directions (SOCD), and the gap between two directions |
| USB port | The same port test as for controllers |
| Guide | Kinds of switches, sizes and terms |

PadVoid reads the depth from Wooting keyboards directly. Other brands need a plugin for the free Wooting Analog SDK, and
most of them have none. The other views work with every keyboard. Windows bundles key presses, so a measured rate above
1000 Hz is blurred.

## Mouse

It works like the keyboard page: PadVoid reads the mouse only while the page is open and the window is in front.

| Part | Shows |
| --- | --- |
| Buttons & wheel | A picture of the mouse with clicks per button, how long you hold them, double clicks from worn switches, and wheel steps that jump back |
| Movement | Polling rate, the path of the last seconds with one dot per report, the time between reports, angle snapping, and movement while the mouse lies still |
| Click & aim | Clicks per second in a five second test, a comparison with a controller or keyboard, a camera test and PadVoid's own delay |
| DPI & sensitivity | The real DPI, measured with a ruler, and the distance for a full turn in several games |
| USB port | The same port test as for controllers |
| Guide | Sensors, switches, sizes and terms |

## Controller mods

A guide to 86 mods for sticks, buttons, triggers, shell, boards and weight. You can sort them by difficulty (easiest or hardest
first), by time, topic or name, filter them by controller, and hide everything that needs soldering. Among them are PhobGCC, Hall effect and TMR
sticks, notches, Sparkplate, tactile Z buttons, mouse click buttons, trigger plugs, snapback modules, wireless kits and
removing the vibration motors. Each one says what it does, which controllers it fits, how hard it is from 1 to 10, how long it takes, what to
watch out for and which test in PadVoid shows if it worked.

- **Where to get them**: Etsy, lists of modders and makers of parts, and good questions for a seller
- **Before you start**: tools and steps that keep a controller alive
- **Before and after**: saves the readings of your controller, so you can compare them once the mod is in

The knowledge comes from public guides and makers. Difficulty and time are estimates, partly from the ratings of iFixit.
PadVoid earns nothing from the links.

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
| Center to edge | First movement to 99% tilt. Smoothing in the controller makes it longer. | Everything before the first report |
| Compare two controllers | Which of two controllers reaches the PC first | The absolute delay of either one |
| Wait for the next report | How long an input waits in the controller, calculated from the polling rate | Time inside the controller, radio, USB and Windows |
| PadVoid display delay | Report reaching PadVoid until the frame is drawn | Graphics card and monitor |
| Reaction test | Flash to press, including your reaction time and the monitor | Nothing, but it cannot separate the parts |
| Camera test | The whole chain, if you film your thumb and the box in slow motion | Nothing; precision depends on the camera's frame rate |

## Input viewer for OBS

The viewer is a separate window that shows only your controller on a plain green background.

1. Click "Input viewer" or press Ctrl+Shift+F6.
2. In OBS, add a Window Capture and choose "PadVoid Viewer". If the picture stays black, set the capture
   method to "Windows 10 (1903 and up)".
3. Add a Chroma Key filter to that source.

The picture of the controller, stick values, clicks per second of the button you click the most, inputs per minute and a
turning controller for the gyro can each be switched on or off under Settings, Input viewer. Without the picture, only the values stay. Background, colors, layout, line width, large sticks and the title bar are
there too. The viewer closes together with PadVoid. Minimizing PadVoid does not affect it.

### Keyboard and mouse

"KBM viewer" opens a second window, "PadVoid KBM Viewer", so that OBS can capture it on its own. Keyboard and mouse
can each be switched off. You can choose which keys it shows, from the ones for movement to the whole keyboard, and add keys per second, keys per
minute, clicks, and a ring for the movement of the mouse.

While this window is open, it shows everything you type in any program, so close it before you enter a password. Nothing is saved.
Games that run as administrator hide their input from it unless PadVoid runs as administrator too.

## Hotkeys

They work while a game or another program is in front, and while PadVoid is minimized.

| Default | Action |
| --- | --- |
| Ctrl+Shift+F6 | Open or close the input viewer |
| Ctrl+Shift+F7 | Select the next controller |
| Ctrl+Shift+F8 | Reset readings |
| Ctrl+Shift+F9 | Show or hide PadVoid |
| Ctrl+Shift+F10 | Disconnect the selected controller |
| Ctrl+Shift+F11 | Open or close the KBM viewer |

Each action can also have a combination of controller buttons that you hold together. The game still
receives those buttons. If another program already uses a combination, the settings page says so.

## Settings

Looks (themes, main and accent color with HSV and RGB sliders, color cycle, corners, sizes), parts (every card
and reading can be switched off), function, hotkeys, input viewer, online data and language. They are stored in
`%APPDATA%\PadVoid\settings.json`.

### Languages

English is the default, whatever language Windows uses. You can choose Norwegian, Spanish, Portuguese (Brazil), French,
German, Italian, Polish, Turkish, Russian, Hindi, Chinese (simplified), Japanese or Korean, and the whole window changes at once.
Norwegian is nearly complete. The others cover the interface, and longer explanations stay in English.

Claude wrote the translations. If one sounds wrong, please say so. They are plain text files in `assets/lang`, with one
English text and its translation per line.

### Special themes

| Group | Themes |
| --- | --- |
| Seasons | Winter, Spring, Summer, Autumn |
| Holidays | New Year, Valentine's Day, St. Patrick's Day, Easter, Midsummer, Halloween, Christmas |
| Games | Melee, Project+, Batman Begins, Pumpkin Jack, Lego Game, Stadium Rush, Paint Party, Tied Together, Pink Dream, Jump and Run, The Forest Sword, Paper Moon Carnival, Tall Grass, Brick Galaxy, Far Planets, The Long Road |
| Movies | Fireflies at Dusk, Air Mail by the Sea, Family Business, Winter Courtyard, Pumpkin Christmas, The Pied Piper |
| Countries | Norge, Germany, France, USA, Russia, Turkey, Sweden (as seen from Norway), South Africa, Japan, China, Canada, Brazil |
| Memes | Drum Before Dawn, LeBron James, Kanye West, Sjørøvernatt, Krokodil am Nil, Swamp Life |

Themes that are made for fans of a certain game, film or meme have a name, scene and texts of their own. Hold the mouse
over one to see whose fans it is for. Seasons and holidays can follow the calendar. Themes cover your own colors without
changing them, and the decorations and the humor can be switched off. PadVoid draws all scenes itself.

![The themes of games](docs/games.jpg)

## Online data

| Source | Used for | When |
| --- | --- | --- |
| [gamepadla.com](https://gamepadla.com) | Lab latency, stick tests and specifications of your model | Automatically, at most once a week per model |
| [gamepadcontroller.com](https://gamepadcontroller.com) | Which functions to test on your model | Automatically, at most once a month. A built-in list is used if this is off or fails. |
| [GitHub](https://github.com/VANDAV0ID/padvoid-pc/releases) | New versions of PadVoid | Automatically, at most every six hours. See [Updates](#updates). |
| USB ID Repository, SDL, Wikipedia | Registered maker, known names, background | Only when you click "Look up online" |

The first two can be switched off under Settings, Online data, and the check for updates under Settings, About. They see your internet address and the name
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
passes the compiler's checks for Linux but has not been run on a Linux PC yet. Keyboards and mice are read through evdev as well,
without the depth of Hall effect keys. Keyboard hotkeys, vibration, disabling USB controllers and full PlayStation reports are not implemented there.
You need read access to `/dev/input/event*`, which desktop sessions normally have.

To support another platform, implement the `Backend` trait in `src/backend/mod.rs`. Four methods are required
(`name`, `fingerprint`, `scan`, `open`); the rest are optional.

## Feedback

Any issues and ideas are greatly appreciated. Contact VANDAV0ID (VTninja) on Discord: vtpb

## License

The code is under the [MIT license](LICENSE). The PadVoid logo is VANDAV0ID's own picture and is not part of that license.
PadVoid is not connected to Nintendo, Sony, Microsoft, Valve or any other maker of the controllers, keyboards and games
that it shows. Their names belong to their owners.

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
