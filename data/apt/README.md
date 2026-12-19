`ctrl-space.sources` and the repository's public key, `ctrl-space.asc`, go
into the .deb (`scripts/build-deb.sh`), so that apt, and the COSMIC Store,
get Ctrl Space's updates from https://ctrlspace.dhanzs.dev/apt/. The private
key signs the repository in `.github/workflows/pages.yml`, from the
`APT_SIGNING_KEY` secret. See docs/development.md#apt-repository.
