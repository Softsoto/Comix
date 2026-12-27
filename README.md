<h1><img src="assets/icons/comix/comix.svg" width="44" align="top" alt=""> Comix 5</h1>

**English** · [Español](README.es.md)

The Comix comic book viewer, rewritten in Rust to run on today's computers. It
keeps the interface, icons and shortcuts of version 4, from 2009.

**[Download for Windows or Linux](https://github.com/Softsoto/Comix/releases/latest)** · portable on Windows, nothing to install

![Four of the six themes: Clearlooks, Viñeta, Moderno and Moderno oscuro](images/en/themes.png)

## What it does

- Opens CBZ/ZIP, CBR/RAR, CB7/7z, CBT/tar (also gzip, bzip2 and xz), LHA, PDF
  and DRM-free Kindle books (AZW3/MOBI), plus loose images: JPEG, JPEG XL, PNG,
  GIF, TIFF, WebP and BMP. Animated GIF, WebP and PNG files play.
- Archives split into parts (`.part1.rar`, `.r00`, `.7z.001`, `.cbz.001`):
  open any part and the whole comic is read.
- Password-protected ZIP, 7z, RAR and PDF files. Comix can remember the
  password if you ask it to (on Windows, encrypted with your user's protection).
- Continuous mode for webtoons and long strips: pages follow one another and
  scroll without breaks.
- Image colour profiles (ICC) and CMYK print scans shown in their real colours;
  huge images are displayed at 100% without being reduced.
- ComicInfo.xml data (series, number, authors, summary) in Properties.
- Remembers the page where you left each comic and continues from there.
- Goes to the next comic or folder, jumps ten pages at a time, goes to a page
  while showing its thumbnail, or opens one at random.
- Mouse back and forward buttons, double click for full screen, and touch
  gestures (swipe to turn the page, pinch to zoom).
- Double page (with the cover alone and the gap between pages if you like),
  manga mode, magnifying lens, rotation (also based on page size), full screen
  and slideshow.
- Zoom with `Ctrl` + wheel from any mode, and a fixed size mode.
- Brightness, contrast, saturation and sharpness, with a histogram, and
  inverted colours for reading at night.
- Keyboard shortcuts you can change, and "Open with" to send the page to your
  own programs with keys 1 to 9.
- Copy the page, save it as an image, print it, or move the file to the trash.
- A single window if you prefer: files you open go to the one already running.
  On Windows it can also be minimised to the notification area.
- Library with covers, collections, search, sorting by name, size or date, a
  "Recent" collection, and watched folders that add new comics by themselves.
- Bookmarks with notes, comments, and an editor to reorder or remove pages.
- English and 15 more languages, and high-density displays.
- Themes: Clearlooks, from 2009, Industrial and Niebla; Moderno and Moderno
  oscuro (dark), with the Inter typeface and line icons; and Viñeta, which turns
  the program into a comic magazine, with a cover header showing the page
  number, thumbnails drawn as panels, speech balloons for messages, printing
  dots and inked icons.
- Skins: anyone can make their own in Preferences > Appearance, with an editor
  that shows every change at once, and share it as a small `.comixskin` file.

## Screenshots

| Double page | Lens |
| --- | --- |
| ![Double page](images/en/double-page.png) | ![Lens](images/en/lens.png) |

| Library | Archive editor |
| --- | --- |
| ![Library](images/en/library.png) | ![Archive editor](images/en/edit.png) |

| View menu | Preferences | Enhance image |
| --- | --- | --- |
| ![View menu](images/en/menu.png) | ![Preferences](images/en/preferences.png) | ![Enhance image](images/en/enhance.png) |

## Shortcuts

| Key | Action |
| --- | --- |
| `Page Down` / `Page Up` | Next / previous page |
| `Shift+Page Down` / `Shift+Page Up` | Ten pages forward / back |
| `Space` | Move on in reading order |
| `Ctrl+N` / `Ctrl+P` | Next / previous comic in the folder |
| `Ctrl+Shift+N` / `Ctrl+Shift+P` | Next / previous folder |
| `Ctrl+G` · `Ctrl+Shift+R` | Go to a page · random page |
| `F` · `D` · `M` · `V` | Full screen · double page · manga mode · continuous mode |
| `B` · `W` · `H` · `S` · `A` | Best fit · width · height · fixed size · manual zoom |
| `Ctrl` + wheel | Zoom |
| Mouse back / forward buttons | Previous / next page |
| Double click | Full screen |
| `G` · `E` · `Tab` | Lens · enhance image · page details |
| `Ctrl+C` · `Ctrl+Shift+S` · `Delete` | Copy the page · save it · move to the trash |
| `1` … `9` | "Open with" commands |
| `Ctrl+O` · `Ctrl+L` · `Ctrl+R` | Open · library · reload |

All of them can be changed in Preferences > Shortcuts.

## Windows

Download the ZIP, extract it and open `comix.exe`. The program is not signed, so
Windows SmartScreen may show a warning the first time.

RAR files are read with the `tar.exe` included in Windows 10 and 11. If it
cannot read one, Comix tries WinRAR or 7-Zip when they are installed.
Password-protected RAR files need WinRAR or 7-Zip.

PDF files are drawn by an engine written in Rust, with no external programs.

## Linux

Download `Comix-5.3.0-linux-x64.tar.gz` (x86-64, glibc 2.35 or later: Ubuntu
22.04, Debian 12, Fedora 36 or newer). To install it for your user, with its
entry in the applications menu:

    tar xzf Comix-5.3.0-linux-x64.tar.gz
    cd Comix-5.3.0-linux-x64
    ./install.sh            # ./install.sh --uninstall to remove it

It works with X11 and Wayland. RAR files need `bsdtar` (package
`libarchive-tools`), `unrar` or `7z`; those with a password, `unrar` or `7z`.

So far Linux has been tested automatically, on Ubuntu 22.04 with a virtual
display. [Reports](https://github.com/Softsoto/Comix/issues) from real desktops
are welcome.

## Command line

    comix [-f | --fullscreen] [-l | --library] [PATH]

## Building

    cargo build --release
    cargo test

Linux also needs the X11, Wayland and OpenGL headers; the list is in
`.github/workflows/linux.yml`. Every change is built and tested on Windows and
Linux, and opened on a virtual display on Linux. The interface tests open no
windows and do not use the GPU: they leave captures in `target/ui`.

## Contributing

Bugs, ideas and changes: see [CONTRIBUTING.md](CONTRIBUTING.md).

## Credits and licence

- [Original Comix](https://comix.sourceforge.net/) © 2005-2009 Pontus Ekberg.
  Icons by Victor Castillejo.
- Version 5, in Rust © 2026 Sebastian Sotomontes.
- Icons from the Tango project and the DejaVu typeface. Inter (Rasmus
  Andersson), Comic Neue (Craig Rozynski and Hrant Papazian) and Bangers (Vernon
  Adams) typefaces, under the SIL OFL 1.1; their licences are in `assets/fonts`.
  The icons of the Moderno and Viñeta themes were drawn for Comix. Libraries are
  listed in `THIRD-PARTY.txt`.
- Translators are listed in Help > About > Credits.
- The pages in the screenshots are from *Little Nemo in Slumberland*, by Winsor
  McCay (1905-1906), in the public domain.

Free software under the GNU GPL, version 2 or later. See [COPYING](COPYING).
