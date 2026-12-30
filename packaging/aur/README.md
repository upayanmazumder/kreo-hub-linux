# AUR packages

| Package | Source | Update |
|---|---|---|
| `kreo-hub-linux` | Source tarball of the GitHub release | The release workflow |
| `kreo-hub-linux-git` | The `main` branch | By hand, only when its PKGBUILD changes |

The release workflow publishes `kreo-hub-linux` when the `AUR_SSH_PRIVATE_KEY` repository secret exists. Without the secret it skips the AUR step.

## Version tracking

The in-tree `kreo-hub-linux/PKGBUILD` tracks the latest release. Each release pull request from release-please updates its `pkgver` line. The `x-release-please-version` comment on that line marks it for release-please. `pkgrel` stays at `1`.

The in-tree `sha256sums` stays at `SKIP`, because the source tarball exists only after the tag. The release workflow reads the tarball checksum from `SHA256SUMS` and writes it into the copy that it publishes to the AUR.

To install a release from the tagged tree, run `makepkg -si` in `packaging/aur/kreo-hub-linux`.

## Test a package

Build in a clean chroot. The `devtools` package provides `pkgctl`.

```sh
cd packaging/aur/kreo-hub-linux-git
pkgctl build
namcap PKGBUILD ./*.pkg.tar.zst
```

## Set up the AUR once

1. Register an account at https://aur.archlinux.org/register.
2. Create an SSH key for the AUR.

   ```sh
   ssh-keygen -t ed25519 -f ~/.ssh/aur -C aur
   ```

3. Add the contents of `~/.ssh/aur.pub` to your AUR account under My Account.
4. Tell SSH to use the key for the AUR. Add these lines to `~/.ssh/config`:

   ```
   Host aur.archlinux.org
     IdentityFile ~/.ssh/aur
     User aur
   ```

5. Push each package once. Repeat these steps for `kreo-hub-linux` and `kreo-hub-linux-git`.

   ```sh
   git clone ssh://aur@aur.archlinux.org/kreo-hub-linux.git aur-kreo-hub-linux
   cp packaging/aur/kreo-hub-linux/* aur-kreo-hub-linux/
   cd aur-kreo-hub-linux
   makepkg --printsrcinfo > .SRCINFO
   git add PKGBUILD .SRCINFO kreo-hub-linux.install
   git commit -m 'Added kreo-hub-linux'
   git push origin master
   ```

   The first push of `kreo-hub-linux` needs a published release. Its source tarball comes from the release files. Run `updpkgsums` before `makepkg --printsrcinfo` to replace `SKIP` with the real checksum.

6. Give the release workflow the key.

   ```sh
   gh secret set AUR_SSH_PRIVATE_KEY -R upayanmazumder/kreo-hub-linux < ~/.ssh/aur
   ```

The next release then updates `kreo-hub-linux` in the AUR.
