# Publishing Markdown Studio on GitHub

Once this is set up, you publish a new version by creating a **Release** on GitHub.
GitHub then builds the app for Windows, Mac and Linux by itself (about 10–15 minutes),
attaches the downloads to the release, and everyone's copy of Markdown Studio shows an
"Update available" pop-up and can install it with one click.

## One-time setup

1. **Create the repository.** On github.com click **New repository**, name it (for example
   `markdown-studio`) and make it **Public** (the in-app updates can only read public releases).
2. **Upload the project.** Easiest with **GitHub Desktop**: *File → Add local repository*,
   choose this `app` folder, let it create the repository, then *Publish repository*.
   Everything in the folder goes up, including the hidden `.github` and `.cargo` folders,
   `Cargo.lock` and `vendor`; they're all needed. Build output, test pictures and the big test
   files are left out automatically (see `.gitignore`).
3. **Allow the build to publish files.** In the repository go to *Settings → Actions → General →
   Workflow permissions* and choose **Read and write permissions**. Save.

Every time you push changes, the **Check** workflow builds the app and runs its tests on Windows,
Mac and Linux. A red cross in the *Actions* tab means something broke on one of them.

## Publishing a version

1. Make sure the version number in `Cargo.toml` is the one you want (ask Craft Anything:
   *"get version 0.2.0 ready to publish"*). Upload the changes with GitHub Desktop
   (*Commit*, then *Push*).
2. On GitHub open **Releases → Draft a new release**.
3. Under **Choose a tag**, type the version with a `v` in front, e.g. `v0.1.0`, and pick
   *Create new tag on publish*. The tag must match the version in `Cargo.toml`, or the build stops
   and tells you.
4. Give it a title, write what's new, and click **Publish release**.
5. Watch the **Actions** tab. When the "Release" run turns green, the release has these files:
   - `markdown-studio-windows-x86_64.exe`
   - `markdown-studio-macos-universal` (Intel and Apple silicon Macs)
   - `markdown-studio-linux-x86_64`
   - `SHA256SUMS.txt` (fingerprints to check a download)

## How updates work

- Copies built by the Release workflow know their repository (it's stamped in at build time), so
  they ask GitHub for the newest release when they start and every 12 hours.
- If it's newer, a pop-up offers **Install now**, **Remind me later** or **Skip this version**.
  The download is checked against `SHA256SUMS.txt` before it replaces the program, then
  **Restart now** starts the new version. Settings carry over.
- Copies built on your own computer have no repository, so they never check.
- Copies in protected folders (like *Program Files*) can't replace themselves; the pop-up then
  points to the release page instead.

## Testing a build without publishing

In **Actions → Release → Run workflow** you can build all three versions without making a
release; the files appear at the bottom of that run as *markdown-studio-all*.

## Things to know

- The app isn't code-signed, so Windows and Mac warn the first time it runs (the README tells
  people what to click). A code-signing certificate (Windows) and an Apple Developer membership
  (Mac) remove these warnings; they can be added to the build later.
- People also need Python with MarkItDown installed; the README explains how.
