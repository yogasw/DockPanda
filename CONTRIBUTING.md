# Contributing

Open a PR to develop from a feature branch. Include the user behavior, commands run and results. For desktop behavior, include the OS and workflow artifact used. Keep local profile data and integration credentials out of commits.

Document public Rust APIs with Rustdoc and SDK behavior with TSDoc. Explain invariants and failure behavior in comments. Update the versioned contract and examples in the same PR when the wire behavior changes.

Adapters belong outside the core. Add their platform requirements and a deterministic test fixture where feasible. Keep core tests runnable without a GUI or a live service.

A Windows installer can be reviewed from PR CI before release promotion. When a batch is ready, bump VERSION in develop. The promotion workflow opens a single PR to master. Preserve the Develop-Head trailer when squash merging it, then review the generated master-to-release PR. The publication workflow publishes the verified packages and checksums after merge.

Repository setup for release automation uses a release credential named DOCKPANDA_RELEASE_TOKEN with the access required to read Actions, push only the promotion branches and open PRs. Optional GEMINI_API_KEY and DOCKPANDA_GEMINI_MODEL enable language-model summaries. Commit and PR titles supply the default release notes.
