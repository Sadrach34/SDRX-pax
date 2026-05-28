```
            ███████╗██████╗ ██████╗ ██╗  ██╗      ██████╗   ████╗  ██╗  ██╗
            ██╔════╝██╔══██╗██╔══██╗╚██╗██╔╝      ██╔══██║ ██╚ ██╗ ╚██╗██╔╝
            ███████╗██║  ██║██████╔╝ ╚███╔╝ █████ ██████║ ██╚   ██║ ╚███╔╝
            ╚════██║██║  ██║██╔══██╗ ██╔██╗       ██║     ████████║ ██╔██╗ 
            ███████║██████╔╝██║  ██║██╔╝ ██╗      ██║     ██║   ██║██╔╝ ██╗
            ╚══════╝╚═════╝ ╚═╝  ╚═╝╚═╝  ╚═╝      ╚═╝     ╚═╝   ╚═╝╚═╝  ╚═╝
```

<div align="center">

# sadrach34 / Sdrx-pax

**Interactive package picker** — pacman + AUR (yay) in a unified TUI.

![](https://img.shields.io/github/last-commit/Sadrach34/SDRX-pax?style=for-the-badge&color=cba6f7&labelColor=1e1e2e&logo=git&logoColor=cdd6f4)
![](https://img.shields.io/github/stars/Sadrach34/SDRX-pax?style=for-the-badge&color=f38ba8&labelColor=1e1e2e&logo=starship&logoColor=cdd6f4)
![](https://img.shields.io/github/repo-size/Sadrach34/SDRX-pax?style=for-the-badge&color=a6e3a1&labelColor=1e1e2e&logo=files&logoColor=cdd6f4)

</div>

---

<div align="center">
  <h2>· what is it ·</h2>
</div>

`pax` simplifies the process of searching and installing packages by combining `pacman` (official repositories) and `yay` (AUR) into a single, unified `fzf` interface. Built with Rust for maximum speed and efficiency.

---

<div align="center">
  <h2>· features ·</h2>
</div>

<details open>
<summary><b>Core</b></summary>
<br>

| Feature | Description |
| --- | --- |
| **Dual-Source Search** | Instantly search across official repos and the AUR simultaneously. |
| **Smart Caching** | High-speed package loading (<50ms from cache). |
| **Installed Indicator** | Visual confirmation (`✓`) for packages already present. |
| **Multi-Selection** | Select multiple packages using `TAB` to install at once. |
| **Integrated Updates** | `CTRL-U` triggers a full system update via `update.sh`. |
| **Interactive Previews** | Real-time view of descriptions, versions, and dependencies. |

</details>

---

<div align="center">
  <h2>· keybindings ·</h2>
</div>

| Key | Action |
| --- | --- |
| `↑ ↓` | Navigate list |
| `Type` | Filter current list |
| `TAB` | Toggle selection |
| `Enter` | Install selected packages |
| `Ctrl+A` | Select all visible results |
| `Ctrl+U` | Execute full system update |
| `ESC` | Quit |

---

<div align="center">
  <h2>· installation ·</h2>
</div>

### AUR (Recommended)

Install using your favorite AUR helper:

```bash
yay -S sdrx-pax-git
```

### From Source

```bash
git clone https://github.com/Sadrach34/SDRX-pax.git
cd SDRX-pax
chmod +x install.sh
./install.sh
```

### What the installer does

- Builds the Rust project in release mode.
- Places the binary in `~/.local/bin/pax`.
- Sets up the necessary scripts for updates.

---

<div align="center">
  <h2>· dependencies ·</h2>
</div>

| Package | Required | Purpose |
| --- | --- | --- |
| `rust` | Yes | to build from source |
| `fzf` | Yes | TUI engine |
| `yay` | Yes | AUR integration |

---

<div align="center">
  <h2>· maintenance ·</h2>
</div>

The package list is automatically cached at `~/.cache/pax/packages.txt`. The cache invalidates if:
- The pacman sync databases are updated.
- 24 hours have passed since the last AUR fetch.

---

<div align="center">
  <h2>· credits ·</h2>
</div>

Repository maintained by [sadrach34](https://github.com/Sadrach34).

---

## License

Distributed under **MIT License**. See `LICENSE`.
