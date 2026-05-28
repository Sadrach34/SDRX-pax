# Sdrx-pax 📦

> An interactive, high-performance TUI package manager for Arch Linux and CachyOS.

<!-- AXI_ART_PLACEHOLDER -->
<!-- Espacio reservado para el arte Axi -->

`pax` simplifies the process of searching and installing packages by combining `pacman` (official repositories) and `yay` (AUR) into a single, unified `fzf` interface. Built with Rust for maximum speed and efficiency.

## ✨ Features

- **Dual-Source Search:** Instantly search across official repos and the AUR simultaneously.
- **Smart Caching:** High-speed package loading (from ~2.3s for raw AUR fetch down to <50ms from cache).
- **Installed Indicator:** Visual confirmation (`✓`) for packages already present on your system.
- **Multi-Selection:** Select multiple packages using `TAB` and install them all in one go.
- **Integrated Updates:** Press `CTRL-U` to trigger a full system update via a dedicated script.
- **Interactive Previews:** View detailed package descriptions, versions, and dependencies in real-time.
- **Optimized for CachyOS:** Built-in support for CachyOS repositories and `yay` usage patterns.

## 🚀 Installation

```bash
git clone https://github.com/Sadrach34/SDRX-pax.git
cd SDRX-pax
chmod +x install.sh
./install.sh
```

The installation script will:
1. Build the Rust project in release mode.
2. Place the binary in `~/.local/bin/pax`.
3. Set up the necessary scripts for updates.

## 🛠 Usage

Simply run:
```bash
pax
```

### Keybindings
- `Type`: Filter packages.
- `TAB`: Toggle selection.
- `ENTER`: Install selected packages.
- `CTRL-A`: Select all visible results.
- `CTRL-U`: Execute full system update (`update.sh`).
- `ESC`: Exit.

## 📦 Requirements

- `rust` (to build from source)
- `fzf` (the engine for the TUI)
- `yay` (for AUR integration)

## 🔧 Maintenance

The package list is automatically cached at `~/.cache/pax/packages.txt`. The cache invalidates if:
- The pacman sync databases are updated.
- 24 hours have passed since the last AUR fetch.

---
*Developed by Sadrach34*
