## 8. docs/TESTING.md

Purpose: control when validation happens and prevent repetitive testing.

Keep this policy compact but explicit.

### Core rule

Validation is event-driven, not continuous.

Default workflow:

```text
inspect → implement → review → validate only if justified
```

Review means reading code/diffs and reasoning about correctness.

Validation means executing commands intended to prove correctness, including:

- tests
- builds
- linters
- type checks
- format checks
- browser/UI checks
- API calls
- validation scripts
- deployment checks
- equivalent verification commands

Do not avoid this policy by calling testing "verification".

### During implementation

Do not validate after every edit or intermediate step.

Batch related implementation changes first.

Use code inspection and reasoning while implementing.

Do not run baseline tests at the start of a routine task unless:

- reproducing an existing failure, or
- the user explicitly requests before/after validation.

### When validation is justified

Run validation when at least one applies:

1. The user explicitly asks for testing or verification.
2. The change affects executable behaviour and a focused check is reasonably needed.
3. The change is high-risk, such as authentication, permissions, security, payments, migrations, data loss, concurrency, or critical integrations.
4. A check is needed to diagnose an observed failure.
5. Validation is required before release, deployment, merge, or final delivery.

For documentation, comments, planning files, copy changes, and clearly non-executable edits, do not run tests unless there is a specific reason.

### Validation level

Always use the lowest sufficient level:

1. **No command validation** — docs/text/non-executable changes.
2. **Static review** — inspect changed code/diff only.
3. **Targeted validation** — run the smallest directly relevant check.
4. **Broader validation** — only when the change has wider impact.
5. **Full validation** — only for broad/high-risk/release work or explicit user request.

### Frequency rules

- Normally validate once near the end.
- Prefer targeted checks over full suites.
- Do not rerun a successful check unless a later relevant change could invalidate it.
- Do not rerun a failing check unless a relevant change was made or there is a new diagnostic hypothesis.
- Do not run multiple tools that prove essentially the same thing.
- The existence of tests does not by itself require running them.
- Do not create new tests solely to validate a small change unless requested or genuinely needed for regression coverage.

### Debugging exception

When diagnosing an observed failure, iterative targeted validation is allowed.

Each rerun must follow:

- a relevant code/configuration change, or
- a new diagnostic hypothesis.

Do not repeatedly rerun unchanged commands hoping for a different result.

### Commands
Build with cargo build --release on x64 Windows with the Windows SDK. Package target/release/Splice-Edit.exe as Splice-Edit-v<version>.exe in dist and the project root before cargo clean. Use cargo test --release -- --include-ignored --test-threads=1 for media changes. The tests use the installed dist engine via a hard link when available and download it otherwise. Use serial execution for the shared test directory.
