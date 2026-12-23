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

If the workflow fails, fix the problem, delete the tag (`git push origin :v1.0.0` and `git tag -d v1.0.0`), and tag again.
