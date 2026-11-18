# Publishing a GitHub release

The release workflow builds three native packages:

| Download | Rust target | System |
|---|---|---|
| `serial-monitor-vVERSION-windows-x86.zip` | `i686-pc-windows-msvc` | Windows, 32-bit |
| `serial-monitor-vVERSION-windows-x64.zip` | `x86_64-pc-windows-msvc` | Windows, 64-bit |
| `serial-monitor-vVERSION-linux-x64.tar.gz` | `x86_64-unknown-linux-gnu` | Linux, 64-bit |

Windows uses GitHub's installed MSVC tools and statically links the C runtime. Linux builds on Ubuntu 22.04 and targets systems with glibc 2.35 or newer; it is not a universal static Linux executable. A graphical desktop, OpenGL drivers, libudev and a desktop portal for dialogs are needed. See README for serial permissions.

## First-time repository setup

Create an empty GitHub repository called `serial-monitor`, then run in this project folder (replace YOUR_USERNAME):

```powershell
git init
git branch -M main
git add .
git commit -m "feat: add Serial Monitor"
git remote add origin https://github.com/YOUR_USERNAME/serial-monitor.git
git push -u origin main
```

`target`, `dist`, and generated packages are ignored. Commit source, Cargo.lock, documentation and `.github/workflows/release.yml`. Choose and add a LICENSE before distributing under an open-source license; this project currently does not declare one.

In GitHub, open **Actions → Build releases → Run workflow** on `main` first. This checks formatting, runs core tests and Clippy, builds optimized binaries and makes three downloadable Actions artifacts. It does not create a release without a version tag. The first CI run is the verification of Windows x86/MSVC and Linux builds; these targets have not been built on this local workstation.

## Make a versioned release

1. Set `[package].version` in Cargo.toml, for example `0.1.0`. Keep Cargo.lock synchronized if you change the version (run `cargo check` with your working toolchain and commit the lockfile).
2. Commit and push the release changes.
3. Create and push the matching tag:

```powershell
git tag -a v0.1.0 -m "Serial Monitor v0.1.0"
git push origin v0.1.0
```

The tag must exactly match Cargo.toml. GitHub Actions builds all three targets, then creates a **draft** release with their archives, generated release notes and SHA-256 checksums. No personal access token or additional secrets are required; the release job uses the repository's GITHUB_TOKEN with contents-write permission. Organization policy must permit that workflow permission.

Open **Releases**, review the draft, download and smoke-test the packages on their target systems, edit the notes, then click **Publish release**. Run the Windows executables by double-clicking; extract Linux's archive and run `./serial-monitor` from its extracted directory.

For the next release, bump the version and use a new tag such as `v0.1.1`. If a build fails, fix it and verify via Run workflow before tagging the next version. Do not reuse a published version tag.
