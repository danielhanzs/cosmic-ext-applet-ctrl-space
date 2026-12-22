# Automated Publishing & Store Distribution

Ctrl Space publishes automatically from every `v*` Git tag via
[`.github/workflows/release.yml`](../.github/workflows/release.yml) and
[`.github/workflows/pages.yml`](../.github/workflows/pages.yml).
**Snapcraft is intentionally excluded.**

## Pipeline overview

```text
./release.sh X.Y.Z "notes"
  ├─ bumps Cargo.toml, Cargo.lock, metainfo.xml, flatpak/*.json,
  │  packaging/aur/PKGBUILD{,-bin}, packaging/rpm/ctrl-space.spec
  ├─ refreshes flatpak/cargo-sources.json and runs cargo test --release
  ├─ pushes tag vX.Y.Z → triggers .github/workflows/release.yml:
  │   ├─ builds .deb (ubuntu-24.04)
  │   ├─ builds .tar.gz + .AppImage (ubuntu-24.04)
  │   ├─ builds .rpm (fedora:41)
  │   ├─ publishes immutable GitHub Release with SHA256SUMS.txt
  │   ├─ triggers pages.yml → rebuilds signed APT repo & ctrlspace.dhanzs.dev
  │   ├─ publish-aur  (if AUR_SSH_PRIVATE_KEY secret is set)
  │   ├─ publish-copr (if COPR_WEBHOOK_URL secret is set)
  │   └─ publish-obs  (if OBS_WEBHOOK_URL secret is set)
  └─ updates ../cosmic-flatpak PR branch for COSMIC Store
     (and Flathub's flathubbot auto-updates from x-checker-data on tag push)
```

## One-time setup per store

### 1. GitHub Release & signed APT repo (Debian / Ubuntu / Pop!_OS / Mint / Kubuntu)
- Already active. Requires `APT_SIGNING_KEY` repository secret (matching
  `data/apt/ctrl-space.asc`).

### 2. COSMIC Store (`pop-os/cosmic-flatpak`)
- Already active via `release.sh` using the `../cosmic-flatpak` fork.

### 3. Flathub (COSMIC Store, KDE Discover, Fedora Software, openSUSE, Mint, …)
1. Fork `https://github.com/flathub/flathub` and branch `new-pr`.
2. Add `io.github.danielhanzs.CosmicExtAppletCtrlSpace.json`,
   `cargo-sources.json`, and `flathub.json` from `flatpak/`.
3. Open a PR against `flathub/flathub` (`new-pr` branch).
4. Once accepted, Flathub's `flathubbot` automatically detects new `v*` tags via
   the `x-checker-data` entry already configured in the manifest.

### 4. Arch Linux AUR (`ctrl-space` and `ctrl-space-bin`)
1. Create an account at <https://aur.archlinux.org> and upload a dedicated SSH
   public key.
2. Add the matching private key as GitHub repository secret
   `AUR_SSH_PRIVATE_KEY`.
3. Push the initial empty/seeded repositories for `ctrl-space` and
   `ctrl-space-bin` once; every future tag automatically updates `PKGBUILD` +
   `.SRCINFO` with verified SHA256 checksums.

### 5. Fedora COPR (Fedora, Nobara, Bazzite — `dnf` & Discover)
1. Create a COPR project pointing to
   `https://github.com/danielhanzs/cosmic-ext-applet-ctrl-space` using spec file
   `packaging/rpm/ctrl-space.spec` (SCM build, `fedora-41` / `fedora-42` /
   `rawhide` chroots).
2. Copy the COPR Custom Webhook URL into GitHub repository secret
   `COPR_WEBHOOK_URL`.

### 6. openSUSE Build Service / OBS (Tumbleweed, Slowroll, Leap)
1. Create a package in OBS with `_service` pulling tags from GitHub and using
   `packaging/rpm/ctrl-space.spec`.
2. Create an OBS webhook token and save the trigger URL as GitHub repository
   secret `OBS_WEBHOOK_URL`.

### 7. Nix / NixOS
- Users can already install directly from `flake.nix`:
  `nix run github:danielhanzs/cosmic-ext-applet-ctrl-space`
- Optional later: submit a PR adding the package to `NixOS/nixpkgs`.
