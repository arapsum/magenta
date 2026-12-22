# Security policy

## Alpha scope

The current security scope is the experimental Alpha candidate,
`0.1.0-alpha.1`. Include the build commit when available. The release target
is Ubuntu 24.04 amd64 on Wayland and X11. ChatGPT browser sign-in is the
production provider. Anthropic and local Ollama are experimental chat
previews. See the [Alpha support and privacy contract](docs/alpha.md) and the
[threat model](docs/threat-model.md).

## Report privately

If **Report a vulnerability** is available in the repository’s [Security
advisories](https://github.com/arapsum/magenta/security/advisories), use that
form. Availability depends on the repository’s settings. [GitHub private
reporting guide](https://docs.github.com/en/code-security/how-tos/report-and-fix-vulnerabilities/report-privately).

If the form is unavailable, open an issue asking maintainers for a private
security contact. Keep the public issue to that request. Share the details
once a private channel is available. [GitHub coordinated disclosure
guide](https://docs.github.com/en/code-security/concepts/vulnerability-reporting-and-management/coordinated-disclosure).

In the private report, include the affected version, your platform, the
security impact and redacted observations from a disposable profile or
synthetic project. Keep credentials, private prompts and files, raw logs,
keyring exports and database backups out of reports. **Report a problem** in
Settings opens public issue forms for ordinary bugs. Settings → About lets
you inspect the allowlisted diagnostic summary before sharing it.
[Diagnostic summary implementation](crates/ui/src/app/settings_window/about.rs).
