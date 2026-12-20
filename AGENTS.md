# LiteCloud repository guidelines

## Releases

- When bumping to a stable application version (`X.Y.Z`, including `0.y.z`),
  write release notes in `docs/releases/<debian-version>.md` in the same change.
  Use the full version from `debian/changelog`, including its Debian revision.
- Summarize user-facing changes and state any upgrade instructions or
  compatibility concerns. Keep the notes in English and French.
- Application versions with a suffix such as `alpha`, `beta` or `rc` are
  pre-releases. The release script supplies their generic testing message.
