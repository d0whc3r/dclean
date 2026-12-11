# Testing dclean

Each dclean test checks behavior that a user or a caller sees, through a public seam: a rendered view, a drawn terminal screen, the `dclean` binary, or a public function. A test mocks only a boundary that a test cannot run for real, such as the HTTP API of the UI. Run `make test` for the unit and integration tests, and `make e2e` for the browser journeys. CI runs both.

## Contents

- [Commands](#commands)
- [Seams and mock boundaries](#seams-and-mock-boundaries)
- [Rules for a new test](#rules-for-a-new-test)
- [Audit of issue 27](#audit-of-issue-27)

## Commands

| Command | What it runs |
| --- | --- |
| `make test` | Vitest in each package, then `cargo test --locked --workspace`. |
| `make e2e` | Builds the UI and `dclean`, then runs Playwright on `dclean web`. |
| `cargo test -p dclean-tui --test e2e` | The TUI journeys with a real `App`. |
| `cargo test -p dclean` | The CLI tests, which run the `dclean` binary. |
| `make test-mounts` | The ignored tests of `crates/core/tests/real_mounts.rs` on real mounts. Linux only. |

`make e2e` needs Chromium once: run `pnpm --filter @dclean/desktop exec playwright install chromium`. Set `DCLEAN_BIN` to test another `dclean` binary.

`make test-mounts` runs `scripts/test-mounts.sh`. The script builds the test binary, then starts an unprivileged user and mount namespace with `unshare --user --map-root-user --mount` from util-linux. In the namespace, it puts a tmpfs mount and a bind mount in `app/node_modules` of a temporary folder. The source of the bind mount is on the filesystem of that folder, so the scan finds it only in the mount table (issue #132). The script then runs the tests with `--ignored` and `DCLEAN_MOUNT_TEST_DIR` set to that folder. The tests check that the scan does not count the files on the mounts, and that the trash and delete refuse `app/node_modules` and keep every file. These tests cover the mount check of the clean (issue #106). The unit test `delete_stops_at_another_device_and_names_the_child` in `crates/core/src/trash.rs` covers the device check of the delete (issue #105). Without `DCLEAN_MOUNT_TEST_DIR`, the tests fail. The script first mounts a tmpfs in a test namespace. When the kernel or the container does not allow that mount, the script fails and names the setting to change. The Quality workflow runs it after the Rust tests, and `make ci` does not, because macOS cannot run it.

## Seams and mock boundaries

| Layer | Seam | Mock boundary |
| --- | --- | --- |
| Web journeys | `apps/desktop/e2e`: Chromium on `dclean web` | None. A temporary HOME holds the projects. |
| UI components | Testing Library on the rendered view | The `@dclean/api` client or `fetch`. |
| UI logic | Pure functions in `lib/` and `features/*/` | None. |
| TUI journeys | `crates/tui/tests/e2e.rs`: keys in, drawn text out | None. A real `App` on a temporary HOME. |
| TUI views | `Model` with `Loaded::*` and key actions | None. Data goes in through `Loaded::*`. |
| CLI | `crates/cli/tests/*.rs`: the `dclean` binary | None. A temporary HOME and `XDG_CONFIG_HOME`. |
| Core and app | Public functions on temporary folders | None. |

The web journeys use the rules in `apps/desktop/e2e/fixture.ts`. The `flaky` rule fails until a file `ok` exists, and the `slow` rule runs `sleep 60` so that a test can cancel it. The fixture also writes the app "Fixture App" for the Apps view. A spec that sets `test.use({ holdGit: true })` gets a `git` that sleeps and a Git repository in `web`, so a scan stays running until Stop.

## Rules for a new test

- Assert what a user sees: text, a role, a URL, a file on disk, an exit code, or JSON output. Do not assert a class name, a query key, a call count, or a private field.
- Load test data through the path that the app uses: the mocked API in the UI, `Loaded::*` in the TUI, and files on disk for the CLI.
- Wait for a condition, never for a fixed time. Use `expect` with its retry in Playwright, and a bounded poll in Rust. `waitForTimeout` and `thread::sleep` are not allowed in the tests.
- Keep a TUI snapshot only for a layout that text asserts cannot describe. The six snapshots that remain cover the narrow Cleanup, the Overview, Cleanup at two widths, the delete confirm, and the help.
- Make the test fail once before you trust it: break the code or invert the assert, and run it.

## Audit of issue 27

The audit read each test and gave it a verdict. "Keep" means the test checks behavior at a public seam. The other verdicts were applied in the same change.

| Test | Verdict | Change |
| --- | --- | --- |
| `overview/queries.test.ts` | delete | Its polling check moved into `DiskMeter.test.tsx`. |
| `shell/DiskMeter.test.tsx` | rewrite | It mocks the API, not the cache, and asserts the text. |
| `lib/jobs.test.ts` | rewrite | One table test of the query keys, not two. |
| `overview/Summary.test.tsx` | rewrite | A real router, and full strings such as "3.0 GiB". |
| `apps/AppCells.test.tsx` | rewrite | No class name assert. |
| TUI model and overview tests | rewrite | Data through `Loaded::*`, and asserts on drawn text. |
| 12 TUI snapshots | delete | Text asserts replace them. |
| `cli` `df_report_*` | rewrite | The JSON check that compared a value with itself is gone. |
| `app` `disk_usage_*` | rewrite | It checks the result, not the mount cache. |
| All other tests | keep | They check behavior at a public seam. |

The audit also found gaps, which now have tests:

- Web: each main journey of the UI, in `apps/desktop/e2e`.
- CLI: `scan --json`, `clean --dry-run`, `history --json`, `df`, a rule with `enabled = false`, the refusal of a protected path or a path that is not a candidate, the exit code of a failed clean command, `--method delete` without a terminal, and `config init`.
- TUI: a scan and a delete with a real `App`, Esc on a running scan, the `eco:` filter typed by hand, the error text, and a window smaller than 40x12.
