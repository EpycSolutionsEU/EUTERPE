# EUTERPE Application Structure

> **Status:** Binding
> **Scope:** The `application/` directory of EUTERPE
> **Source:** EpycSolutions Group Development Standard, EUTERPE `AGENTS.md` §8.1

## 1. Purpose

This document describes how the `application/` directory is organised: the
desktop shell (Tauri v2), the React frontend and the Rust command layer. It
exists so that new code is placed consistently and the structure stays
predictable. It is a structural reference, not a feature specification.

## 2. Top-level layout

| Path | Responsibility |
| --- | --- |
| `application/index.html` | Vite entry document. Detects the `?surface=tray` query and loads the tray popup surface. |
| `application/src/` | React + TypeScript frontend (see section 3). |
| `application/src-tauri/` | Tauri v2 desktop shell: Rust command layer and platform integration. |
| `application/package.json` | Frontend scripts and dependencies. |
| `application/tsconfig.json` | Strict TypeScript configuration. |
| `application/vite.config.ts` | Vite build configuration. |

## 3. Frontend (`application/src`)

The frontend uses a **feature-first** layout. Cross-cutting code lives in `ui/`,
`lib/` and `app/`; everything else is grouped by the domain it belongs to.

| Path | Responsibility |
| --- | --- |
| `src/main.tsx` | Entry point. Chooses the shell or the tray surface and mounts it inside `I18nProvider`. |
| `src/app/` | Application shell: `app.tsx` (router + layout), `navigation.tsx` (route table), `language-switch.tsx`. |
| `src/ui/` | The EUTERPE design system. Import UI through `ui/index.ts`, never style controls locally. |
| `src/ui/audio/` | Audio-specific design-system components (meters, channel strip, controls, selectors). |
| `src/lib/` | Cross-cutting, domain-agnostic code: `api`, `types`, `format`, `hooks`, `mixer`, `updater`, `i18n/`. |
| `src/lib/i18n/` | Translation layer: `index.tsx` (provider + `t`), `en.ts` and `de.ts` dictionaries. |
| `src/features/<domain>/` | One folder per feature domain, for example `features/mixer/`, `features/devices/`, `features/settings/`. |
| `src/styles.css` | Tailwind entry and legacy convenience classes. |

### 3.1 Feature folders

A feature folder owns everything specific to its domain. A route-level screen is
named `<domain>-section.tsx`; sub-components, view models and helpers live next
to it in the same folder or in a nested subfolder when the folder would
otherwise grow too large (for example `features/settings/account/`).

Current domains: `overview`, `mixer`, `devices`, `streams`, `routing`,
`profiles`, `diagnostics`, `settings`, `tray`.

### 3.2 Conventions

- **File names** are `kebab-case` (`local-mixer-section.tsx`, `plan-card.tsx`).
- **Directory names** are `kebab-case`.
- **Relative imports are extensionless** (`../../lib/api`, `./navigation`).
  TypeScript runs without `allowImportingTsExtensions`, so a `.ts`/`.tsx`
  suffix in a specifier is an error.
- **Comments and JSDoc are written in English.** The user interface stays
  bilingual through i18n keys; no user-visible string is hard-coded in a
  component.
- **No barrel files** unless a module is deliberately a public entry point
  (`ui/index.ts`, `ui/audio/index.ts`, `lib/i18n/index.tsx`).
- TypeScript is strict and enables `noUnusedLocals` / `noUnusedParameters`, so
  unused imports and locals fail the build.

### 3.3 Adding a feature

1. Create `src/features/<domain>/<domain>-section.tsx` with the screen component.
2. Add its entry to the route table in `src/app/navigation.tsx`.
3. Add UI through `ui/index.ts`; add data access through `lib/api.ts`.
4. Add translation keys to both `lib/i18n/en.ts` and `lib/i18n/de.ts`, using a
   `<domain>.*` key prefix.
5. Run `npm run typecheck` from `application`.

## 4. Desktop shell (`application/src-tauri/src`)

| Path | Responsibility |
| --- | --- |
| `main.rs` | Binary entry point; delegates to the library. |
| `lib.rs` | Tauri builder, plugin setup, window/tray setup and command registration via `generate_handler!`. |
| `commands/` | The `#[tauri::command]` surface, split by domain (`audio`, `devices`, `hosting`, `settings`, `profiles`, `routing`, `streams`, `diagnostics`, `pairing`, `peers`, `app`). `commands/mod.rs` declares the modules and re-exports their public items. |
| `cloud/` | Account backend client split by concern (`account`, `profile`, `sync`, `billing`, `links`). `cloud/mod.rs` re-exports the shared helpers and view types. |
| `tray.rs` | Native tray icon and menu wiring. |
| `state.rs` | Shared application state managed by Tauri. |

### 4.1 Conventions

- **File names** are `snake_case` (Rust convention).
- **Comments and doc comments are written in English.**
- Commands are registered exactly once in `lib.rs`; the module path in
  `generate_handler!` must match the re-exported path in `commands/mod.rs` or
  `cloud/mod.rs`.
- The central backend URL is resolved from the `EUTERPE_BACKEND_URL`
  environment variable at compile time. Export it before any Cargo build.

## 5. Build and verification

Run frontend commands from `application/`:

```
npm run typecheck     # tsc --noEmit
npm run build         # tsc --noEmit && vite build
```

Run Rust commands from the repository root:

```
export EUTERPE_BACKEND_URL=https://backend.invalid
cargo check --workspace --all-targets
cargo test --workspace
```

## 6. Related documents

- [Architecture documentation index](README.md)
- [EUTERPE agent rules](../../AGENTS.md)
- [Dependency and open source management](../development/dependency-and-open-source.md)
