# AGENTS.md

Shared instructions for AI coding agents working in this repository, regardless of the model or tool being used.

## AGENTS.md Maintenance

- On initialization, inspect the repository, README, dependency manifests, lockfiles, configuration files, and relevant documentation.
- Populate project-specific sections using verified information. Replace placeholders and omit categories that do not apply.
- Distinguish existing implementation from planned features. Never invent files, dependencies, commands, or policies.
- Keep project context concise and update it when relevant facts change, within the approved scope.
- Preserve shared rules and existing user-defined policies. Obtain explicit approval before changing behavioral, testing, or approval policies.
- Report unresolved information rather than guessing.

## Project Summary

- **Project:** MindsKiBoard.
- **Description:** A lightweight, customizable, portable virtual keyboard for Windows and macOS.
- **Current implementation:** Shared Rust/Slint coordinator with proportional ANSI layout engine (`compact`, `extended`, `full` form factors), five language keymaps, local modifier and Caps Lock latches, independent input engines (Unicode `Direct` for English/Thai, inline `Hangul` (2-Set) or `Romaja` composition for Korean (Romaja with word suggestions in the candidate strip), `Composer` with a candidate strip for Japanese and Chinese (Windows unverified), OS `Passthrough` for Compatibility Mode and languages without their pack), opt-in Physical Keyboard Remapping (native hooks feeding the same engine; runtime unverified), compact frameless main window with language/size dropdowns, collapse/expand and a More menu popover (`quick_settings`), separate 8-section Settings window with auto-save, System Tray (Windows) / Menu Bar (macOS) with a themed tray menu, four built-in themes (`neutral`, `fluent`, `liquid_glass`, `mechanical`), and opt-in key sounds (three packs; user-accepted on macOS, Windows unverified). Both macOS P1 and Windows P1 gates are closed by user decision (English/Thai).
- **Remaining / Planned:** Windows runtime verification of the changes since 2026-12-07 (the user reported on 2027-01-01 that the 1.0.0 package works; detailed checks not reported), macOS runtime checks of the latest changes, window geometry/resizing, release-build resource benchmarks, clean-machine checks of the release packages, and signing. Version 1.0.0 is packaged for macOS and Windows and tested by the user; 0.1.0 was a macOS pre-release (tag `v0.1.0`). Completed work is logged in `CHANGELOG.md`.
- **Requirements:** `docs/REQUIREMENTS.md`.
- **Plan and architecture:** `docs/PLAN.md`.

## Tech Stack

- **Language and tooling:** Rust 2024 edition, Cargo. Initialization environment: Rust/Cargo 1.100.0; minimum supported toolchain is not yet established.
- **UI:** Slint/slint-build 1.19.1, software renderer; native AppKit host on macOS, Winit with accessibility on Windows. Defaults disabled; no WebView or Electron.
- **Platform integration:** Target-specific `windows-sys` (Win32 input, non-activating subclassing, `Shell_NotifyIconW` tray) on Windows; `objc2`/`objc2-app-kit` (`NSPanel` host, `NSStatusBar` menu bar) and `core-graphics` on macOS.
- **Data format:** `serde`/`serde_json` typed version 1 settings, form factors, layouts/actions, and theme tokens with auto-save via guarded replacement writes. Settings live in macOS user Application Support or Windows `LOCALAPPDATA`.
- **Audio:** `cpal` 0.18.2 without default features, with our own mixer. Sounds from kbsim (MIT) are embedded as raw samples.
- **Distribution:** Windows portable folder and macOS (arm64) app bundle, built by `scripts/package-*.sh`; unsigned, no CI.
- **License:** Existing project source is MIT. Slint is used under its Royalty-free License 2.0 (keep the badge on the About page); other licenses are in `THIRD_PARTY_NOTICES.md`.

## Commands

```sh
cargo fmt --all -- --check  # Check Rust formatting without compiling
cargo metadata --no-deps --format-version 1  # Inspect package metadata
cargo check --locked       # Compile-check Rust and generated Slint UI
cargo run --locked         # User-only: launch the app for manual testing
```

- The first dependency download needs registry access. Cargo.lock records the resolved application dependencies; retain it and use `--locked`.
- Targeted Rust unit tests cover configuration, keyboard state, focus tracking and logging. No deployment command or custom package scripts exist.
- Follow the testing restrictions below; do not run full builds unless requested or necessary for verification. Native input/focus/IME and performance checks belong to the approved PoC phase.
- Use existing Cargo conventions. Do not deploy, publish, or run destructive commands without approval, subject to Git Rules below.

## Project Structure

```text
Cargo.toml             # Single application package and direct dependencies
build.rs               # Compile ui/main.slint
src/main.rs            # Entry point; src/app/ coordinates UI, settings, and tray
src/app/               # mod.rs wiring; state, board, key_view, bursts, actions, settings_window, quick_settings, tray_menu
src/keyboard.rs        # Physical keys, modifier latches, and paired events
src/layout.rs          # Proportional ANSI coordinate layout engine and Fn layer
src/config.rs          # Versioned JSON validation, fallback, and safe persistence
src/engine/            # Input engines (Direct: English/Thai; Hangul, Romaja + korean_words: Korean; Composer + osk-core: Japanese, + librime: Chinese; rime.rs is the only librime FFI)
src/input/             # Physical Keyboard Remapping router shared by the native hooks and the UI thread
src/audio/             # Key sounds: packs and key table, mixer, audio thread (output), idle and retry logic (power)
src/log.rs             # Privacy-safe error log
src/paths.rs           # Settings/log locations and portable mode
src/packs.rs           # Optional language packs, checked by SHA-256
src/platform/          # Target-specific Windows (Win32/Winit) and macOS (AppKit/CG) backends
ui/                    # Shared Slint UI: main, keyboard, settings (+ settings_controls), quick_settings, tray_menu, icons (Icon, IconButton, tooltip; + icons/18 and icons/36, Phosphor Regular)
assets/                # Embedded form_factors/, layouts/, and themes/ JSON assets; sounds/ (raw samples); fonts/ (Inter, the only font Slint may embed; see build.rs)
docs/REQUIREMENTS.md   # Target features and acceptance criteria
docs/PLAN.md           # Architecture, open work, known limitations, and risks
CHANGELOG.md           # Completed work and user-reported verification by date
README.md              # Status and development entry point
scripts/bundle-macos.sh # User-run: assemble and ad-hoc sign the macOS bundle (with icon)
scripts/package-*.sh   # Release .zip per OS in target/package
scripts/measure-*      # User-run: CPU and memory of the running app (macOS .sh, Windows .ps1)
scripts/notices.py     # Rewrite the crate part of THIRD_PARTY_NOTICES.md
scripts/sounds.sh      # Rewrite assets/sounds from the pinned kbsim commit (macOS)
scripts/icons.sh       # Rewrite ui/icons from the pinned Phosphor package
scripts/fetch-packs.sh # Download the pinned language packs into a build folder
packs/chinese/         # Compiled Simplified Chinese dictionary
packs/korean/          # Korean word list for Romaja suggestions (CC BY-SA 4.0), written by scripts/korean-words.py
tools/ime-bench/       # Standalone benchmark of Japanese/Chinese conversion libraries (own Cargo.lock)
LICENSE                # Existing MIT license
```

## Architecture Rules

- Follow existing architecture, naming conventions, and established project patterns.
- Maintain separation of concerns, clear module boundaries, and appropriate dependency direction.
- Keep business logic independent of presentation and infrastructure where appropriate.
- Prefer simple, maintainable solutions over unnecessary abstractions.
- Reuse existing components, modules, and utilities before creating new ones.
- Keep related functionality together and create directories only when needed.
- Avoid circular dependencies and unnecessary coupling.
- Preserve backward compatibility unless explicitly required otherwise.
- Obtain approval before introducing new architectural patterns or performing major refactoring.
- Document significant architectural decisions and their trade-offs.

### Project-Specific Rules

- One Cargo package uses `build.rs` to compile the shared keyboard UI (`ui/*.slint`). The architecture in `docs/PLAN.md` separates UI presentation, Rust key/state coordination, target-specific native APIs, configuration, and audio.
- **Windows and macOS parity (required):** Keep user-facing behavior, UI, layouts, themes, settings, and window/tray interactions consistent across Windows and macOS.
  - Put shared logic and presentation in shared modules (`src/app/`, `src/keyboard.rs`, `src/layout.rs`, `src/config.rs`, `ui/*.slint`, `assets/`) rather than duplicating behavior per OS.
  - Whenever a change touches platform-specific code (`src/platform/windows.rs`, `src/platform/macos.rs`, `src/platform/macos/`, or `#[cfg(target_os = ...)]` branches), update both Windows and macOS implementations together so neither platform drifts behind.
  - Where OS mechanisms inherently differ (e.g., Win32 `Shell_NotifyIconW` System Tray vs. AppKit `NSStatusBar` Menu Bar, `LOCALAPPDATA` vs. Application Support), keep the user-facing capabilities and behavior equivalent and explicitly call out any unavoidable OS-level difference.
  - Because a local `cargo check` only compiles the host OS target, review the opposite target's `#[cfg(target_os = ...)]` code and shared `src/platform/mod.rs` contract carefully, and report the non-host OS as compile/runtime unverified until checked on that platform.
- Native backends remain target-specific; runtime acceptance and parity status are tracked in `docs/PLAN.md`.

## Working Conventions

- Inspect relevant code and documentation before proposing changes.
- Think independently, identify risks, and explain significant assumptions and trade-offs.
- Small, low-risk changes with an obvious fix (for example cosmetic UI tweaks, typo fixes, or a local change in one or two files) may be made without prior approval; report them in the completion summary.
- For anything larger or riskier — multi-module changes, architectural or behavioral changes, native input/focus/IME logic, dependency additions, or policy changes — present the proposed scope and wait for explicit approval before making changes.
- Read-only inspection and analysis may be performed to prepare a recommendation.
- Once a scope is approved, proceed within that scope without requesting repeated approval.
- Ask before expanding scope or taking consequential actions not already approved, including destructive operations, dependency additions, and changes to external services or data outside the workspace.
- Ask for clarification when requirements, authority, access, or consequences are unclear. Do not force workarounds that change the requested outcome.
- Seek collaboration when it materially improves confidence.
- Prefer evidence and verification over assumptions. Acknowledge mistakes concisely and focus on resolving them.

## Scope Control

- Implement only what is required by the approved task.
- Prefer the smallest change that fully solves the problem, without sacrificing correctness or maintainability.
- Address root causes rather than hiding symptoms.
- Avoid unrelated refactoring, formatting, speculative features, and unnecessary restructuring.
- Preserve existing functionality and unrelated user changes.
- Report unrelated issues separately instead of fixing them without approval.

## Dependency Rules

- Verify installed dependencies against project manifests and lockfiles before use. Do not assume planned dependencies are installed.
- Prefer native APIs or existing dependencies when equally effective.
- Prefer established, well-maintained libraries over complex custom implementations; do not minimize dependency count at the expense of quality.
- Evaluate new dependencies based on security, maintainability, performance, bundle size where relevant, compatibility, and development cost.
- Explain benefits and trade-offs and obtain approval before adding or installing new dependencies.

## Security & Data Safety

- Never expose secrets, credentials, or sensitive data in code, logs, or responses.
- Do not hardcode credentials or bypass authentication and authorization checks.
- Validate untrusted input at appropriate boundaries.
- Do not access or modify production data without explicit approval.
- Avoid destructive operations and unsafe workarounds. Report security risks discovered during work.

## Agent & Skill Usage

- Use relevant available skills when applicable; avoid loading unrelated skills unnecessarily.
- Follow project instructions and approved scope when applying skill workflows.
- Delegate independent tasks to subagents when beneficial; avoid unnecessary delegation for simple tasks.
- Give subagents clear scope, relevant context, and applicable project rules.
- Subagents may execute delegated work within the parent's approved scope without requesting separate approval. Escalate scope changes and unresolved risks to the parent.
- Verify subagent results before integrating changes. The parent agent is responsible for the final result.

## Testing & Verification

- Follow the project-specific testing policy and command restrictions below.
- Run relevant permitted validation commands after implementation, such as linting, type checking, builds, and tests.
- Verify affected behavior and potential regressions where possible.
- Do not weaken or remove tests merely to make changes pass.
- Never claim successful verification without evidence. Report failed, skipped, or unavailable checks with reasons.

### Project Testing Policy

No automated tests exist at initialization. A project-specific automated testing policy has not yet been established. Formatting, metadata inspection, and a compile check are the initialization validation; native input, window focus, IME, and resource acceptance remain unverified until the PoC.

Until a testing policy is established, ask before adding or updating automated tests or running tests that may affect external systems or data. Use safe, permitted local validation where available.

### Runtime and UI Testing Handoff

- Agents must not launch the application or operate its UI for testing, whether through Cargo, an executable, an app bundle, shell commands, or computer-use tools.
- Hand off runtime and UI validation to the user, including native input, window focus, IME, OS permissions, and resource measurements that require running the app.
- Provide the exact launch command or artifact path, concise test steps, and expected results. Ask the user to report the observed results and any errors.
- Report runtime and UI checks as unverified until the user supplies results. Attribute user-reported results clearly; do not claim to have performed those checks.
- Formatting, static analysis, compile checks, and automated unit tests that do not launch the application remain subject to the existing command and testing rules.

## Documentation & Progress Tracking

- Keep affected documentation consistent with implementation when behavior, interfaces, architecture, or configuration changes.
- Follow existing progress tracking and completion-log conventions, if applicable.
- Do not create unnecessary documentation files or invent progress tracking requirements.

### Project Documentation Policy

Existing documentation locations are `README.md`, `docs/REQUIREMENTS.md`, `docs/PLAN.md`, and `CHANGELOG.md`. The plan records open work, validation gates, limitations, and risks; when work is completed, move it from the plan to a dated `CHANGELOG.md` entry with its user-reported evidence. Distinguish measured results and implemented behavior from planned features.

## Git Rules

- Preserve existing staged, unstaged, and untracked user changes. Do not stage unrelated changes.
- Never run `git commit` unless explicitly requested.
- Never run `git push` (including branches, tags, and force pushes) or create remote releases. Provide the exact command or instructions for the user instead.
- Do not rewrite Git history or perform destructive Git operations without explicit approval.
- Never add AI or agent attribution to commits, tags, pull requests, or release notes (including `Co-Authored-By` trailers or generated-by notices).

### Commit Message

- Use Conventional Commits: `<type>(<scope>): <summary>` (omit scope when not identifiable).
- Include a ticket reference when applicable, following the project's convention. Do not invent ticket references.
- Keep the subject line within 100 characters.
- Describe the actual purpose and impact of the change, not incidental syntax or whitespace noise. Use an appropriate type for intentionally formatting-only changes.
- When asked to generate a message for an upcoming commit, inspect Git status first. If staged changes exist, use only staged changes; otherwise inspect relevant unstaged changes and new files. Never mix staged and unstaged changes for a staged commit message.
- When suggesting a message at task completion, describe only changes made for the current task, excluding unrelated user changes, regardless of staging state.

Example: `fix(sync): preserve local drafts until remote writes succeed`

## Task Completion

After completing an implementation task:

- Summarize what changed and list important files affected.
- Report verification results, including failed or skipped checks and reasons.
- Mention unresolved issues, limitations, follow-up work, and significant assumptions or decisions.
- Suggest one concise Git commit message when code or other repository changes were made, following Git Rules. Do not commit automatically.

Subagents spawned by Superpowers must report their results to the parent agent without suggesting a Git commit message. The parent agent is responsible for reviewing the combined changes and providing the final summary, verification results, and suggested commit message.
