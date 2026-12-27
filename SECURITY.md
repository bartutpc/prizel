# Security Policy

## Privacy & Offline Model

- **Local-only processing:** Prizel converts all files locally on your machine. Files are never uploaded to any external server.
- **No telemetry:** Prizel does not collect usage analytics, crash reports, or tracking data.
- **Manual update checks only:** Prizel never contacts the network in the background. The GitHub Releases API is queried only when you explicitly click *Check for updates* in Settings → About.
- **Engine installation:**
  - On Windows, portable engine downloads performed by the in-app engine manager are verified against pinned SHA256 checksums (or installed via `winget` where applicable).
  - On Linux, external engines are installed via your system package manager (`pkexec` batch install prompt).
- **Release verification:** Every GitHub Release includes a `SHA256SUMS.txt` file so you can verify downloaded installers and CLI binaries before running them.

## Supported Versions

| Version | Supported |
| --- | --- |
| 1.3.x | Yes |
| < 1.3 | No |

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for security vulnerabilities.

Instead, report vulnerabilities privately via GitHub Security Advisories:
https://github.com/bartutpc/prizel/security/advisories/new

Include as much detail as possible (affected version, OS, reproduction steps, and impact) so we can verify and address the issue quickly.
