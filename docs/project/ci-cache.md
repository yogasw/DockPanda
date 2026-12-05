# CI cache measurements

DockPanda's CI keeps the Rust build cache with `Swatinem/rust-cache`. The `measure-cache` workflow shows what that cache is worth by running the same checks twice on the same commit and comparing job durations.

## What it does

`.github/workflows/measure-cache.yml` runs on demand (**Actions → measure-cache → Run workflow**). It calls the full `pr-check` workflow twice:

1. **Cold run.** The Rust cache key gets a suffix that is unique to this run (`-cold-<run id>-<attempt>`), so no saved cache can match. Every job compiles from scratch.
2. **Warm run.** Starts after the cold run finishes and uses the normal key, so jobs restore the cache a previous run on the branch saved.

When both runs end, a summary job reads the job timings from the Actions API and writes a table to the run's step summary:

| Job | Cold | Warm | Saved |
|---|---|---|---|
| verify | … | … | … |

Each row is one `pr-check` job (`verify`, `windows`, `unix` per platform, `android`, `android-emulator`, `ios`). A job that failed or was skipped shows its conclusion next to its time.

## How the key suffix works

`pr-check.yml` takes an optional `cache_suffix` input and passes `v0-rust<suffix>` to `rust-cache` as `prefix-key`. With an empty suffix the prefix is the action's default (`v0-rust`), so normal runs keep using the caches they already have. Only the measurement workflow sets a suffix.

## Running it

- **Ref:** leave the `ref` input empty to measure the commit the workflow was started on, or give a branch, tag or SHA.
- **First run after a cache was evicted.** If nothing is saved under the normal key yet, the warm run is also cold. Run the workflow again and use the second table as the steady-state number.
- **Cost.** The cold run builds every platform from scratch and the warm run builds them again, so one measurement uses about as many runner minutes as two full PR checks. Run it when the cache setup changes, not on every push.
- **Cache storage.** The cold run saves a cache under its unique key. Those entries are never read again and are evicted by the repository's normal cache limit.

## Reading the results

The numbers come from shared GitHub-hosted runners, so two measurements of the same commit can differ by several minutes. Compare the saved time per job, and repeat before drawing a conclusion from one run. Record results you rely on in the project tasks page.
