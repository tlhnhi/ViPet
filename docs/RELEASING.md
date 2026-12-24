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

One release has the Windows programs and the Android apps. Their version is the one under `[workspace.package]` in `Cargo.toml`; nothing else needs a number.

1. Set that version, and run `cargo build` to update `Cargo.lock`. Update `CHANGELOG.md` with the date, `docs/release-notes.md`, and the version in `docs/ANDROID-TESTING.md`.
2. Commit, push, and wait until the **CI** and **Android** checks are green. The second one also tries the apps on emulators; their screenshots are in its artifacts.
3. To try the files before there is a release, open **Actions → Release → Run workflow** on GitHub and choose the branch. When it is done, they are in the artifact named `release`.
4. Push a tag with the same version:
   ```
   git tag v2.0.0
   git push origin v2.0.0
   ```
5. The **Release** workflow makes a **draft** release with the programs, the apps, the license texts and the checksums. A version with a `-`, such as `2.1.0-alpha.1`, becomes a pre-release.
6. Open the draft on GitHub, download the files, and try each on a real PC or phone; [ANDROID-TESTING.md](ANDROID-TESTING.md) has the cases for the phone. Then choose **Publish release**.

If a workflow fails, fix the problem, delete the tag (`git push origin :v2.0.0` and `git tag -d v2.0.0`), and tag again.

## The birds in a release

Windows has the masked, the green and the euwing lovebird, and Android the masked and the euwing one. To add another bird, add it to the default list at the top of `tools/package.ps1` or `tools/package-android.ps1`, to the check in `.github/workflows/release.yml`, and to `RELEASED` in the tests of `core/src/character.rs`. Mention it in `README.md`, `CHANGELOG.md` and `docs/release-notes.md`.

## The Android signing key

The repository secrets `ANDROID_KEYSTORE` (the PKCS12 file as base64) and `ANDROID_KEYSTORE_PASSWORD` sign the apps. Keep a private backup of both: without that key, nobody can publish an update that installs over an existing app.
