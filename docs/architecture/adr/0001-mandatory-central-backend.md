# 0001. The central backend is mandatory for its scoped features

- **Status:** Accepted
- **Date:** 2026-12-18
- **Deciders:** EpycSolutions Group
- **Related:** `CHANGELOG.md` ([Unreleased]); fixes the earlier "optional
  backend" integration.

## Context

EUTERPE's account, cloud-sync and billing features were originally wired to an
operator-configurable backend endpoint (`CloudConfig.server_url`), guarded by a
`CloudClient::is_configured()` check and a `CloudError::NotConfigured` path. As
a result the backend behaved as an optional add-on: a build without a configured
URL ran in a "local-only" mode and the account UI hid itself. That does not match
the product architecture, in which the backend (`euterpe-server`) is a mandatory,
centrally operated component for the features it is meant to own.

At the same time, two boundaries must not move:

- **GitHub stays the release platform.** Release publishing, update detection,
  version checks, release metadata and the download of release assets are served
  by GitHub and the existing Tauri updater feed. None of this belongs in the
  backend.
- **Local audio stays local.** Mixing, source discovery, per-source volume,
  metering, local device management, local profiles and direct device-to-device
  audio/streaming must keep working without the backend, and must not be routed
  through it.

## Decision

We will make the central backend mandatory for the features it is intended to
own, and only for those:

1. Account features — registration, authentication, e-mail verification,
   login/logout, password reset, user profiles and account management,
   server-side sessions, device management and assignment, cloud sync of
   settings and mixer profiles, subscription management, premium entitlements
   with server-side checks, and payment/invoice data — always run through the
   central backend.
2. There is no optional backend mode and no parallel local substitute for these
   features: no local authentication, no simulated accounts, no local
   entitlements as a stand-in for the server, and no parallel local account
   management.
3. The backend base URL is a compile-time constant resolved from the
   `EUTERPE_BACKEND_URL` environment variable (`env!` in `euterpe-core`). A build
   without it fails instead of degrading into a local-only mode. There is no
   self-hosting switch and no user-configurable endpoint; `CloudConfig.server_url`,
   `CloudClient::is_configured()`, `CloudError::NotConfigured`,
   `CloudClient::set_base_url()`, the `cloud_set_server` Tauri command and the
   frontend `setCloudServer` action are removed.
4. GitHub remains the sole source for releases and updates. Release publishing,
   update detection, version checks, release metadata and download assets stay on
   GitHub; no second release database and no second update API are added to the
   backend.
5. Local audio and direct device connectivity are unchanged and remain
   independent of the backend. Backend-dependent features surface a correct
   connection/error status (`CloudError::Transport` when unreachable,
   `CloudError::NotSignedIn` when no session) rather than fabricating state.

## Alternatives considered

| Alternative | Reason for rejection |
| --- | --- |
| Keep the configurable endpoint, default it to the central backend | Still optional in effect: an unset/empty value silently yields a local-only build. |
| Keep the URL optional but require a runtime login | Splits the contract across two mechanisms and keeps a "not configured" state the product should not have. |
| Ship a self-hosting mode for third parties | Explicitly rejected: EUTERPE runs a single central backend, not a self-hosted one. |
| Mirror releases/updates into the backend | Duplicates the existing GitHub release and updater infrastructure and diverges from the published release flow. |
| Local fallback authentication/entitlements | Produces trusted-looking local state that the server never authorised. |

## Consequences

### Positive

- The backend is unambiguously the owner of account, sync, subscription and
  entitlement state; there is one source of truth and no parallel local
  implementation.
- A mis-built client cannot silently fall back to a local-only mode: the build
  fails when `EUTERPE_BACKEND_URL` is missing.
- Responsibilities are cleanly separated: backend for accounts/sync/billing,
  GitHub for releases/updates, clients for local audio and direct device audio.

### Negative

- Local Rust builds (`cargo check`/`cargo test`) now require
  `EUTERPE_BACKEND_URL`; it must be exported by developers and set in CI and
  release.
- Release builds fail if the repository variable `EUTERPE_BACKEND_URL` is not
  configured, which is intentional but adds a required project setting.

### Neutral

- The backend's own `not_configured` reply (for example when no payment provider
  is configured) is still surfaced verbatim; only the client-side "backend not
  configured" state was removed.
- The status surface keeps showing the backend base URL, now sourced from the
  compile-time constant.

## Compliance and security impact

- `EUTERPE_BACKEND_URL` is a public, non-secret value stored as a GitHub
  repository variable, not a secret. CI falls back to a placeholder so fork and
  pull-request checks keep working; the release workflow requires a non-empty
  value and fails early otherwise.
- No secrets or personal data are introduced by this change. Local audio keeps
  working offline; backend-dependent features report an honest connection/error
  status.
- This decision aligns with the group standard (backend ownership, least
  surprise, no fabricated state) and does not weaken any security, permission or
  human-oversight requirement.

## Follow-up actions

- [ ] Set the repository variable `EUTERPE_BACKEND_URL` to the production backend
      base URL (required for `release.yml`).
- [ ] Keep `ci.yml` and `release.yml` in sync with the build-time requirement.
- [ ] Document the build-time variable wherever the build is described.
