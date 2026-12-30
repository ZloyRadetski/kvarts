# Making a release

GitHub builds, the maintainer signs. An update is accepted only with a signature by one of the keys in
[packaging/release/allowed_signers](../packaging/release/allowed_signers). Their secret halves are never at GitHub, so a
stolen account cannot send out an update. The versions: `0.2.0`, and `0.2.0-beta.1` (`alpha`, `beta`, `rc`) for early ones.

1. `packaging/release/kvarts-release prepare 0.2.0` writes the version. Read the lists of changes, commit, and bring it to
   `main` at GitHub.
2. `packaging/release/kvarts-release tag 0.2.0`, then `git push origin v0.2.0`. The [workflow](../.github/workflows/release.yml)
   checks the tag, runs the tests, builds on a clean Arch and leaves a **draft**.
3. `packaging/release/kvarts-release sign 0.2.0` downloads the draft and checks that our workflow built it from this very
   tag and that every file in it but the programs is the one in the tag. Then it asks, signs and publishes.

What is signed is the description, `kvarts-V.toml`: the version, the archive's size and SHA-256, and what is new from both
lists of changes. What an installed Kvarts does with it: [UPDATES.md](UPDATES.md).

What the check cannot see is a program changed inside GitHub's own build machine: the programs are trusted because GitHub
vouches for the build.

**The keys.** The main one is `~/.ssh/kvarts-release`; the spare one stays away from the computer and is used with
`KVARTS_RELEASE_KEY=/path/to/it`. An installed Kvarts trusts the keys it came with. If the main key is lost or stolen,
make a new one, put it into `allowed_signers` in place of the old one (and into `install.sh`; a test compares them), and sign that release with the spare key.
