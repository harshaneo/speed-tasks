<p align="center"><img src="brand/icon-256.png" alt="" width="96"></p>

# Speed Tasks

**A task manager for Windows that says in plain words what your PC is doing, and what you can do about it.** Programs, services, what starts by itself, who your PC talks to, and how safe it is, all in one small window.

![The page Programs in Speed Tasks. A list shows what each program uses, a menu next to the game Little Garden offers to close, stop or pause it, and a yellow frame on the right shows who signed it](pictures/programs.png)

It is one file of about 2 MB. Nothing gets installed, and it has no ads and no account.

> **This is an early test version, tried on one PC with Windows 11.** It can stop programs and change settings of Windows. Please read [what has not been tried yet](#what-has-not-been-tried-yet) first.

The programs and the PC in the pictures are made up.

## Try it

1. Download the zip from the [**Releases**](../../releases) page and unpack it.
2. Open `speed-tasks.exe`.

It needs 64-bit Windows 10 or 11. Windows may warn you that the app comes from an unknown publisher, because it is not signed. If you want to go on, choose **More info**, then **Run anyway**. You can also [build it yourself](#build-it-yourself).

## What it can do

### Right now

What uses the most processor, memory, drives and graphics, with the exact numbers and the last 90 seconds below.

![The page Right now, with the four programs that use the most of each part, and curves for processor and memory](pictures/right-now.png)

### Programs

Close, stop or pause a program, or change how important it is. You see who signed its file, which programs started which, and what it talks to. Programs that Windows cannot live without are protected.

### Services

Every service has its button and the choice of when it starts right in its row. You can also stop the services inside a program from the list of programs.

![The page Services. Each row has a choice such as Automatic or When needed, and a red Stop button. One row says Needed instead](pictures/services.png)

### Network

Which program talks to which company, and in which country that company is registered. Press a name to follow only its lines.

![The page Network. Coloured streams lead from programs to companies and on to countries](pictures/network.png)

### Safety

A score, what it is made of, and what helps most. If something is meant to be the way it is, say so, and it stops counting.

![The page Safety with 95 of 100 and advice below](pictures/safety.png)

### And also

- **Starts by itself:** the startup list and the Task Scheduler on one page.
- **Power & processor:** plans, core parking, turbo, and how slow or fast the processor may run.
- **Graphics card:** heat, fan and speed, and tuning for some AMD cards. A change is tried for 20 seconds and undone if you do not keep it.
- **Gaming:** a frame counter that lies over the game, and the settings of Windows that matter for games, each with what it honestly brings.
- **Privacy:** switches for what Windows sends and shows.
- **Test bench:** tests for the processor and the graphics card.
- **Hidden & spies:** looks for programs that hide, and for odd ones.

## What it sends over the internet

Nothing by itself. Three things go out only when you ask for them:

- **The list of companies** for the page Network is downloaded from [iptoasn.com](https://iptoasn.com). After that, everything is looked up on your PC.
- **Ask VirusTotal** sends the fingerprint of a file (SHA-256), never the file. With your own key the answer shows up in the app, and Windows locks the key on your PC. Without one, the page opens in your browser.
- **Look it up on Google** opens your browser with the name of the program.

## If your antivirus warns you

Some antivirus programs may take Speed Tasks for a threat. Kaspersky did so once with version 0.1.0. It is new, it is not signed yet, and it does things that a harmful program could do too: it stops programs and services, changes settings of Windows, and lists who your PC talks to.

It does not read what your programs send or receive. It asks for administrator rights only when something you press needs them, and it gives Windows a plain command for it, such as `--deed stop-service name=Spooler`.

You do not have to believe us. All of the code is here, and GitHub builds the app from it in the open, under [Actions](../../actions). If you are not sure, leave it out.

## What has not been tried yet

- Stopping services and hidden tasks as administrator
- Changing the speed of a graphics card
- VirusTotal with a real key
- The frame counter in a real game, with Vulkan, or in exclusive fullscreen. It was tested with DirectX 9, DirectX 11 and OpenGL.

It does not load a driver of its own, so it cannot change the voltage of the processor.

## Build it yourself

You need [Rust](https://rustup.rs) and nothing else. The app uses no outside packages.

```
rustup toolchain install 1.101.0-x86_64-pc-windows-gnu
cd app
cargo +1.101.0-x86_64-pc-windows-gnu build --release -p speed-tasks
```

The app is then in `app/target/release/speed-tasks.exe`. `cargo test --workspace` runs the tests.

| Folder | What is in it |
| --- | --- |
| `app/tasks` | the app and its pages |
| `app/pc` | everything that asks Windows or changes something |
| `app/window` | the window, drawing and text, shared with [Speed Files](https://github.com/harshaneo/speed-files) |
| `brand` | icon and font |
| `pictures` | the pictures on this page |

## Licence

The code is under the [MIT licence](LICENSE).

The font is [Faculty Glyphic](https://github.com/DylanYoungKoto/FacultyGlyphic), under the SIL Open Font License 1.1. Its text is in [`brand/fonts`](brand/fonts/faculty-glyphic-LICENSE.txt).
