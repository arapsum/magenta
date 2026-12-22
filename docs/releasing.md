# Releasing Magenta Alpha

The release package is an amd64 `.deb` built on Ubuntu 24.04. The Alpha
[support and privacy contract](alpha.md) covers Wayland and X11, Secret
Service, provider availability and local data. Users download updates
manually from [GitHub Releases](https://github.com/arapsum/magenta/releases).

## Build and review a candidate

In a disposable Ubuntu 24.04 amd64 builder, use the candidate commit and
its locked toolchain. The release workflow uses the build dependencies
listed in [packaging/linux/build-dependencies.txt](../packaging/linux/build-dependencies.txt).
Install those packages and the exact release-tool versions from
[release.yml](../.github/workflows/release.yml) inside the builder.
Keep `--features cli` when installing `cargo-about` 0.9.3. Its default
features omit the executable. Check `cargo about generate --help` before
starting the release build.

```bash
output="$(mktemp -d)"
bash scripts/release-bundle.sh v0.1.0-alpha.1 "$output"
cd "$output/assets"
sha256sum --strict --check SHA256SUMS
dpkg-deb --info 'magenta_0.1.0~alpha.1_amd64.deb'
dpkg-deb --contents 'magenta_0.1.0~alpha.1_amd64.deb'
```

The bundle uses the workspace version and extracts its matching changelog
section. Debian's `~` places `0.1.0~alpha.1` before `0.1.0`. The package
installs the program, the `magenta-1` desktop entry and icon, and notices.
`dpkg-shlibdeps` resolves minimum versions for linked Ubuntu libraries.
[The runtime list](../packaging/linux/runtime-dependencies.txt) covers
desktop services, programs, and libraries loaded at runtime. Bubblewrap is
recommended. Chat and project file tools work without it under the same
approval rules. Desktop command execution remains disabled in this Alpha.

For inspection alone, `scripts/package-deb.sh BINARY OUTPUT_DIRECTORY`
builds a package from an existing executable without installing it. Supply
a third argument with the generated notices for release-package inspection.
With the same executable, notices, package inputs, and `SOURCE_DATE_EPOCH`,
the staging step normalizes ownership and timestamps and uses fixed
compression settings. A production binary must come from the Ubuntu 24.04
release build. System library updates and native toolchain differences can
change the binary or its dependency minimums.

### Dependency and package evidence

- Review both RustSec scan reports under `audit/`. The workflow scans
  `Cargo.lock` and the dependency graph embedded in the release executable.
  Vulnerabilities fail the build. Review informational findings and the
  advisory database revision before approving a release. Record the
  disposition of each relevant finding with the candidate commit. Use the
  [RustSec advisory database](https://github.com/rustsec/advisory-db).
- Confirm the CycloneDX document names the exact `.deb` and executable
  hashes. It contains the Cargo dependency graph embedded by
  `cargo-auditable`, identifies build dependencies, records the
  independently distributed ONNX Runtime, and carries the package's
  declared Ubuntu dependencies. The stable Cargo graph can include
  packages beyond the objects linked into the executable. System packages
  and models downloaded at runtime have their own inventories.
- Review the control and ELF reports. The verifier expects a root-owned
  payload, a non-executable stack, system library search paths, no
  maintainer scripts, and the same executable bytes as the audited build.
  Check Ubuntu runtime packages against current Noble security updates.
  Review the native libraries, embedded fonts and other assets, their
  licenses and upstream notices separately from RustSec.
  [Ubuntu Security Notices](https://ubuntu.com/security/notices?release=noble)
- Review the generated notices against the tagged source, including the
  ONNX Runtime mapping, the bundled Lucide and KaTeX asset notices, and
  linked native dependencies. The [notice configuration](../packaging/release/about.toml)
  identifies the abbreviated Apache notice in `cfg_block` by checksum.
  If the checksum changes, inspect the new crate and its license text
  before updating or removing the clarification.
  Review first-run downloads and provider
  limits in the Alpha contract. Retain the candidate digest, audit reports
  and the approval record with the release.

## Rehearse installation and rollback

Use a fresh Ubuntu 24.04 amd64 desktop VM or disposable OS user with a
private keyring and synthetic conversations, images, notes and project files.
Record the package SHA-256, Ubuntu point release, display backend and outcome.
Run the [desktop qualification](development.md#desktop-qualification)
on Wayland and X11 with the candidate package.

1. Verify the candidate checksum. Install it by passing the verified local
   `.deb` path, including its leading `./` or absolute directory, to
   `sudo apt install`. Launch from the desktop and check the version in
   Settings. On a clean test profile without Bubblewrap, use
   `--no-install-recommends` and verify file tools and the capability notice.
   Run Secret Service checks with the service available in the test session.
2. Launch the preceding package, seed the profile and exit Magenta. Record
   the settings, conversations, managed images, notes and one staged
   review. Back up the **complete closed profile** and keyring using the
   [Alpha backup instructions](alpha.md#backups-and-release-gates).
   Keep the preceding package and its checksum separately.
3. Install the candidate over the preceding package. Reopen the profile and
   verify its recorded content, file permissions, and pending review. Quit
   and snapshot that upgraded profile. In the test VM, uninstall with
   `sudo apt remove magenta`. Check the profile again before reinstalling.
   Package removal and purge leave the user's data and keyring in place.
4. Quit Magenta before downgrading. Retain the upgraded profile and compare
   the previous and candidate package checksums with their release records.
   In the disposable VM, preview the package transaction with
   `apt-get --simulate install /path/to/previous.deb`. Install that exact
   verified file with `sudo apt install /path/to/previous.deb` and review the
   proposed downgrade interactively. Restore the **matching pre-upgrade
   profile** to its original locations before launching the preceding
   build. Keep the newer and older profiles separate. Verify that saved
   messages, image files, note revisions, settings, and project reviews
   match the backup.
   [Ubuntu APT reference](https://manpages.ubuntu.com/manpages/noble/man8/apt-get.8.html)

For the first public Alpha, rehearse the upgrade and downgrade with two
locally built candidate versions. Record both build versions and the
profile schema used in the rehearsal. Keep the previous version available
until the replacement passes the same checks.

## Approve publication

1. Use the tag `v<workspace-version>` on the reviewed commit on `main`.
   Protect Alpha tags from unauthorized creation, updates and deletion.
   Configure the `release` environment with required reviewers, prevent
   self-review and restrict deployment to the Alpha tag pattern.
   [GitHub environment protections](https://docs.github.com/en/actions/how-tos/deploy/configure-and-manage-deployments/manage-environments)
2. Set the repository variable `MAGENTA_RELEASE_ENABLED` to `true` once
   the release environment is protected. The tag run tests, lints and
   builds with read-only repository access. The separate publish job
   applies only to the upstream repository, checks the candidate hashes
   and tag commit, and creates a draft with all assets before making the
   prerelease public. It uses write access only for publishing.
3. Review the candidate package, audit evidence, and the installation and
   rollback results before approving the publish job. Record desktop,
   performance, accessibility and security qualification against
   the [Alpha exit criteria](../ROADMAP.md#alpha-exit-criteria). Block
   publication for unresolved data-loss, authentication, sandbox-escape,
   crash-on-launch, or other critical and high-severity release defects.
   If publication fails and leaves a draft, inspect its assets and notes
   before removing that incomplete draft and rerunning the publish job.
   [GitHub release management](https://docs.github.com/en/repositories/releasing-projects-on-github/managing-releases-in-a-repository)

Before leaving Alpha, record stability feedback from actual installations
and match the complete qualification evidence against the Alpha exit
criteria. Keep the release experimental while any release blocker is open.

## Withdraw and triage

Pause publishing by clearing `MAGENTA_RELEASE_ENABLED` and canceling any
active publish job. Record the affected tag, asset digest, observed defect,
and the last known good version. Update the affected release notes with
**Withdrawn** and the recovery instructions. Remove the affected public
downloads where the repository permits asset deletion. For an immutable
release that must stop serving downloads, retain the release evidence
privately, then delete the faulty release and publish the withdrawal
advisory through the project's support channels. Keep the tag and record
of the digest and issue a new version for any replacement.
[GitHub immutable releases](https://docs.github.com/en/code-security/concepts/supply-chain-security/immutable-releases)

Use the relevant [issue form](https://github.com/arapsum/magenta/issues/new/choose)
for crashes, provider failures, agent behavior and packaging problems.
Triage the version, checksum, Ubuntu release, display backend and
reproducibility in a synthetic project first. Accept the sanitized
diagnostic summary after the reporter has inspected it. Route security
and privacy reports through the [security policy](../SECURITY.md).
Keep credentials, project files, prompt text and database backups out of
public issues. Link duplicated reports, record affected versions and
workarounds, and keep a release blocker open until the fix passes its
reproduction and rollback checks.
