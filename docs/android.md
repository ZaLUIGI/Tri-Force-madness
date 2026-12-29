# Android

A small test app that starts the game on Android, with picture, sound and
touch buttons. It answers whether a port is possible. It is not a release.

It runs plain Zakuro plus the buttons. Nothing from `crates/tfh` is in it
yet: no rooms on our server, hero colours, name plate, autosave or updater.

## What it needs

- Android 12 or later (API 31).
- A GPU with Vulkan 1.3 and depth clamping.
- The game recompiled for the phone's processor: `aarch64` for phones,
  `x86_64` for emulators on a PC.

The app holds none of the game. The dump and the recompiled library are
copied to the phone separately, and both stay out of git and out of the
APK, like on PC.

## Building it

Install the Rust targets once:

```
rustup target add aarch64-linux-android x86_64-linux-android
```

Set `ANDROID_HOME`, `ANDROID_NDK_HOME` and `JAVA_HOME`, then run:

```
python tools/build_apk.py aarch64
```

The APK lands in `target/android/`. It is signed with a throwaway key the
script makes there.

The game is recompiled on the PC, with the NDK's clang as the compiler. It
needs `-fPIC`, because 3dsrecomp picks its flags for the computer it runs on:

```
CC="<ndk>/toolchains/llvm/prebuilt/<host>/bin/clang --target=aarch64-linux-android31 -fPIC -fvisibility=hidden"
3dsrecomp build <dump> build/android/aarch64
```

On Windows the result is named `.dll` whatever the target is. Rename it to
`0004000000176F00.so`. Always give a folder: without one, the build
replaces the library the PC version uses.

## Putting the game on the phone

1. Install the APK, open the app once and close it. Android makes the app's
   folder then. If anything else makes the folder first, the app can't read it.
2. Copy the dump (`.cci`) and the `.so` to
   `Android/data/io.github.zaluigi.triforcemadness/files/`.
3. Open the app. It moves the library into its private folder, because
   Android doesn't load code from shared storage, and starts the game.

With `adb`, from the folder with the dump (here `game.cci`) and the `.so`:

```
app=io.github.zaluigi.triforcemadness
adb install Tri-Force-Madness-aarch64.apk
adb shell am start -n $app/android.app.NativeActivity
adb shell am force-stop $app
adb push game.cci 0004000000176F00.so /data/local/tmp/
adb shell "mv /data/local/tmp/game.cci /data/local/tmp/0004000000176F00.so /sdcard/Android/data/$app/files/"
adb shell am start -n $app/android.app.NativeActivity
```

Give the app a few seconds before `force-stop`. Copying over USB or with a
file manager hasn't been tried.

The log is `zakuro.log` in the app's private folder. `adb logcat` shows the
same lines.

## How it works

- `crates/tfh-android` is the app: Android's own `NativeActivity`, no Java,
  and `pad.rs`, which draws the buttons and turns fingers into input. Each
  finger is followed on its own, so the circle pad and a button work together.
- `zakuro::android::run` in the fork finds the game and starts the emulator.
- A finger on the bottom screen touches the game's bottom screen.
- A phone's screen is tall, so Android turns the picture for a game held
  sideways. The renderer draws upright and leaves the turning to the system.
- Android takes the window back when another app comes to the front. The
  presenter lets go of the surface and keeps the device, so the game is still
  there for the next window. The sound closes meanwhile.
- `tfh_on_create`, named in the manifest, starts the activity and ends the
  process when Android closes it. Android waits for the app's thread there,
  and winit never tells that thread to stop.
- Back opens and closes the pause menu, like Escape on PC. The system's bars
  are hidden, and a swipe from the edge shows them.
- The renderer sets descriptors by pushing them. Some drivers can't, the
  Android emulator's among them, so there it keeps sets of its own and
  reuses them (`raster/hardware/descriptors.rs`).

## Results

On a phone with a Snapdragon 8 Gen 2 (Adreno 740, Vulkan 1.3, Android 17),
in the first two and a half minutes of a new game:

| What | Result |
|---|---|
| Picture | right, at 3x resolution |
| Hytopia | 59 to 63 fps while walking and cutting grass |
| Sound | ran dry four times in the first 20 seconds, then not again |
| Processor | about one core |
| Memory | about 800 MB |
| Leaving | five times out and back in Hytopia, the game went on from the same spot |
| Heat | battery from 29 to 32 °C, no throttling |

The driver pushes descriptors. Vertices are shaded on the processor there,
and depth buffers are scaled on it too. Longer play, levels and rooms
haven't been tried on it.

### In the emulator

Measured in the Android 14 emulator on a PC with an RTX 4060, on a tall
720x1280 screen unless noted. These numbers say nothing about a phone, whose
processor and GPU are much slower.

| What | Result |
|---|---|
| Recompiled code | runs, 0.01% interpreted over the first 300 frames |
| Title screen | 60 fps |
| Hytopia | 47 to 51 fps at 3x resolution, on a wide 1280x720 screen |
| Sound | plays, with short gaps in town where the speed drops below 60 |
| Touch | drawn buttons and the bottom screen, each with the circle pad held |
| A new game | goes through the intro into Hytopia, no typing needed |
| Leaving | ten times out and back, a screen lock, and closing from recents |
| Saves | a save from the PC loads, once the game has made its own save folder |
| The `aarch64` build | title, intro and Hytopia run through the emulator's ARM translation, Hytopia at 25 to 29 fps |

In Hytopia the emulator's graphics link takes most of the time: 64% goes
into updating descriptor sets, a call a driver with push descriptors never
gets.

## Known limits

- Android may close the app while another one is in front, mostly when memory
  runs short. What wasn't saved is lost then.
- Leaving the app stops the game. In a room, the others see that player drop out.
- No D-pad, ZL or ZR on screen, and no controllers.
- The pause menu is the one from the PC, with small text. It scrolls, and
  leaves out what Android has no use for: full screen, the camera picture and
  the report. This hasn't been tried on a phone.
- The settings still list a few things that do nothing on a phone, like the
  computer's camera and the window's size.
- The hero of a new game gets the emulator's default name.
- The library only shows games in the app's shared folder.

## Open questions

- Speed and heat over a long session, and in levels and boss fights.
- Which other phones have a GPU driver that is good enough.
- Four kinds of error Vulkan's validation layer reports, on PC too. Image
  barriers inside a rendering change the image's layout (`oldLayout-01181`,
  `None-09553`, `None-09554`), and some image views lack a fitting usage
  (`VkImageViewCreateInfo-image-04441`). PC drivers draw the right picture
  anyway, and so did the phone above. Look here first if the picture is
  wrong on another phone.
- How players would get the recompiled library. Doing it on the phone needs
  a compiler there; doing it on a PC needs a PC.
