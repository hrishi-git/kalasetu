# Working on KalaSetu

Keep the KalaSetu by TPlusPlus identity and artist-friendly language. Use the project's own terminology in documentation and the UI. Read PROGRESS.md for current scope and PLAN.md for longer-term goals.

- Keep Git operations in src-tauri/src/repo.rs. Use argument arrays, machine-readable output and temporary repositories in tests. Never use a person's working project as a test fixture.
- Keep native selection and path checks in Rust. Limit preview concurrency and memory. Do not give the webview unrestricted filesystem or shell access.
- Make local saves and remote publication distinct. Preserve partial staging and untracked work. Never auto-reset, clean or force-push a user's repository.
- Run the Windows checks in README.md. Keep Cargo.lock and package-lock.json tracked. Leave generated binaries and build directories out of source control.
- Update PROGRESS.md after a tested milestone. Document known limitations and the next reproducible test.
