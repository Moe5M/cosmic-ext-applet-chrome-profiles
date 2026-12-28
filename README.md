# Chrome Profiles — COSMIC panel applet

A [COSMIC](https://system76.com/cosmic) panel/dock applet that opens Google
Chrome windows in new or existing profiles from the panel.

Click (or right-click) the Chrome icon in the panel/dock:

```
New Window
New Incognito Window
New Window in New Profile
─────────────────────────
Profiles
  Moe          (last used)
  Komeil
  S
  Type F
─────────────────────────
Quit Chrome
```

- **New Window in New Profile** asks Chrome for its next free profile
  directory (`Profile N`) with `--profile-directory=Profile N`. Chrome
  creates the profile itself, so it is a normal Chrome profile that appears
  in Chrome's own profile switcher and can be renamed there.
- **Profiles** lists every profile from Chrome's `Local State`
  (`profile.info_cache`, ordered like Chrome's profile picker, each with
  Chrome's avatar colour and the last-used marker). Pick one to open a
  window in it.
- **Quit Chrome** closes all Chrome windows.

Flatpak Google Chrome, distribution Google Chrome and Chromium (Flatpak, snap
or package) are detected automatically; `~/.var/app/com.google.Chrome/config/google-chrome`
is preferred, matching what COSMIC's dock calls "Google Chrome".

## How it works

The applet only reads Chrome's `Local State` file for the profile list and
starts Chrome with the matching `--profile-directory` argument
(`flatpak-spawn --host flatpak run com.google.Chrome …` when sandboxed as a
Flatpak applet). No Chrome data is modified and nothing leaves the computer.

## Install

### Flatpak (recommended)

The applet is published in the COSMIC Flatpak repository:

```sh
flatpak remote-add --if-not-exists --user cosmic https://apt.pop-os.org/cosmic/cosmic.flatpakrepo
flatpak install --user cosmic io.github.moe5m.CosmicExtAppletChromeProfiles
```

Then add **Chrome Profiles** in COSMIC Settings → Desktop → Panel or Dock →
Add applet.

### From source

```sh
./install.sh        # build --release and install into ~/.local
./install.sh uninstall
```

For a local Flatpak build:

```sh
flatpak-builder --user --force-clean --install-deps-from=flathub --install build-dir \
    flatpak/io.github.moe5m.CosmicExtAppletChromeProfiles.json
```

## Development

```sh
cargo build          # debug build
cargo test --lib     # profile parsing tests
```

Files:

- `src/chrome.rs` — Chrome detection, `Local State` parsing, profile listing,
  next free profile directory, launching.
- `src/app.rs` — the libcosmic applet: panel button, popup menu.
- `data/` — desktop entry, AppStream metainfo, icon.
- `flatpak/` — Flatpak manifest and generated `cargo-sources.json`.

## License

GPL-3.0-only
