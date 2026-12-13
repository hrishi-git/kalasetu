<p align="center">
  <img src="assets/tplusplus.png" width="280" alt="T Plus Plus Interactive">
</p>

<h1 align="center">KalaSetu · कलासेतु</h1>
<p align="center"><strong>Version control for artists, by TPlusPlus</strong></p>

KalaSetu brings together *kala* (art) and *setu* (bridge). We're building a desktop client that lets artists and developers work in the same Git project, each using tools they know.

**Status — Planning.** This repository contains the product plan. There is no application or installer yet.

## A day with KalaSetu

Imagine opening a character model and seeing who has it reserved before you start editing. After you save, you can review the model and its textures together, describe your changes, and select **Share changes**. If the connection drops, you can see which version is safe on your computer and which one your teammates can download.

## First milestone

- Open a local project or join one hosted on Gitea or GitHub.
- Review changed artwork with thumbnails and reserve files for editing where supported.
- Share selected files, get updates and recover an earlier version as a copy.

We're starting with Windows, a Rust core, Tauri, Git and Git LFS. Standard Git remotes are part of the design. Shared reviews and live reservations may require an optional self-hosted service.

Read the [development plan](PLAN.md) for the proposed architecture, milestones and pilot tests.

## Help shape the workflow

[Open an issue](https://github.com/hrishi-git/kalasetu/issues/new) and tell us which creative tool you use, what you tried to share, and where you got stuck. Please leave out private artwork, credentials and internal repository URLs.
