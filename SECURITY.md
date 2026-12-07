# Security policy

Report a vulnerability in private. Do not open a public issue for it.

## Report a vulnerability

1. Open the **Security** tab of the repository.
2. Click **Report a vulnerability**. This opens a private report with GitHub private vulnerability reporting.
3. Describe the problem, the affected version, and the steps to reproduce it.

You get an answer in the report. Read [Privately reporting a security vulnerability](https://docs.github.com/en/code-security/security-advisories/guidance-on-reporting-and-writing-information-about-vulnerabilities/privately-reporting-a-security-vulnerability) for the mechanics.

## Supported versions

Only the latest release gets security fixes.

## Scope

These parts need the most care:

- Cleanup: dclean must never remove a path that is not a candidate, and never follow a symlink.
- `dclean web`: it must listen on `127.0.0.1` only, need its session token, and refuse a foreign `Host` header.
- The MCP server: it must never delete permanently, and it can move to the Trash only when `allow_trash = true`.
