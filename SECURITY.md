# Security

PulseControl deals with device hardware and may be launched with administrator permissions for certain vendor controls. Never use an untrusted build with elevated privileges.

If you discover an issue with privilege boundaries, hardware access, or local configuration, report it privately using GitHub Security Advisories when available. Do not attach credentials or unredacted personal diagnostics to a public issue.

The application has no cloud service or network-based telemetry. Hardware controls are capability-dependent, and unsupported interfaces should fail without attempting raw firmware writes.
