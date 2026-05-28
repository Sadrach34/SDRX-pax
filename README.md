# pax

Interactive package picker for Arch Linux. Search and install packages from pacman (official repos) and AUR via yay — all in one fuzzy-search interface.

## Usage

```
pax
```

Type to filter, `TAB` to select multiple, `ENTER` to install, `ESC` to quit.  
`CTRL-A` selects all visible results.

Preview pane (right side) shows full package info for the highlighted package.

## Requirements

- `fzf` — `sudo pacman -S fzf`
- `yay` — AUR helper ([install](https://github.com/Jguer/yay))
- Rust toolchain (for building)

## Install

```bash
git clone https://github.com/Sadrach34/Sdrx-pax
cd Sdrx-pax
chmod +x install.sh
./install.sh
```

This builds a release binary and symlinks it to `~/.local/bin/pax`.

## How it works

First run fetches all packages from pacman and yay in parallel (~2–3s), then caches the list to `~/.cache/pax/packages.txt`. Subsequent runs load from cache (~50ms). Cache invalidates automatically when pacman sync databases change or after 24h (for AUR).

Packages are color-coded by source:
- `[core]` / `[extra]` / `[multilib]` — official repos
- `[cachyos-*]` — CachyOS repos  
- `[aur]` — AUR packages
