# Publishing ViPet

## The first time

1. Choose the name and email address that your commits show. **They become public.** GitHub gives you a private address under Settings → Emails:
   ```
   git config user.name "Your public name"
   git config user.email "ID+username@users.noreply.github.com"
   ```
2. Make the first commit:
   ```
   git add .
   git commit -m "ViPet 1.0.0"
   ```
3. Sign in and create the repository. This makes the code public:
   ```
   gh auth login
   gh repo create ViPet --public --source . --push
   ```

## Every version

1. Set `version` in `Cargo.toml`, run `cargo build` to update `Cargo.lock`, and put the version and date in `CHANGELOG.md`.
2. Commit, push, and wait until the **CI** check on GitHub is green.
3. Push a tag with the same version:
   ```
   git tag v1.0.0
   git push origin v1.0.0
   ```
4. The **Release** workflow builds a program for each bird, the license texts, and the checksums, and puts them in a **draft** release.
5. Open the draft on GitHub, download the programs, and try each on a real PC. Then choose **Publish release**.

A release has the masked, the green and the euwing lovebird. To add another bird, add it to the default list at the top of `tools/package.ps1` and to `RELEASED` in the tests of `src/character.rs`, and mention it in `README.md`, `CHANGELOG.md` and `docs/release-notes.md`.

## Every Android version

1. Raise `versionCode` and `versionName` in `android/app/build.gradle`, and update `CHANGELOG.md`, `docs/release-notes-android.md`, the version in `docs/ANDROID-TESTING.md`, and the download link in `README.md`.
2. Commit, push, and wait until the **Android** check is green. It also tries the apps on emulators; their screenshots are in its artifacts.
3. Push a tag with that version, such as `android-v1.0.0`, or `android-v1.1.0-alpha.1` for a test version. Do not use `v…`, which releases the Windows programs.
4. The workflow makes a **draft** release, or a pre-release for a test version. Publish it with **Set as the latest release** off, because the download link for Windows leads to the latest release.

The repository secrets `ANDROID_KEYSTORE` (the PKCS12 file as base64) and `ANDROID_KEYSTORE_PASSWORD` sign the apps. Keep a private backup of both: without that key, nobody can publish an update that installs over an existing app.

## If a workflow fails

If the workflow fails, fix the problem, delete the tag (`git push origin :v1.0.0` and `git tag -d v1.0.0`), and tag again.
