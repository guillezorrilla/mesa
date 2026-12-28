# ADR-0063: Prepare Mesa releases from a verified main tag

Status: proposed, amends ADR-0017 and the manual release path in ADR-0049
Date: 2026-12-27

## Context

The 1.6.4 bump (#1852) changed eleven files including generated website pages and deleted a change file. Every merge between preview and the bump could leave another change out. The Rust binary embeds CHANGELOG.md at compile time. The Linux builders lack Node. The unsigned desktop build now overlaps verification (#1854), so stamping only the signing checkout would ship different versions.

## Decision

The owner runs `pnpm release patch|minor|major|beta [--dry-run]`. The command pins a clean full checkout to GitHub's main tip, checks the exact main push's CI and verify job, and shows the tag and notes. It rechecks before a single create-ref request through the owner's gh sign-in. GitHub does not atomically compare main and create a tag. A concurrent merge after the final read cannot retarget that request. Only the verified SHA can be tagged.

The Release workflow checks the event ref, tag target, main ancestry, version order and verification. It prepares one patch with the package, Tauri, Rust command table and offline changelog changes. All verification and build checkouts apply that run's SHA-256 checked patch at the event SHA. Main keeps its development version. The tag supplies the release version. Full verification, parallel builds, protected approval, signing, notarisation and attestations stay in place. The build number remains the commit count.

The newest checked-in stable section anchors history. Replay subsequent published versions in numeric order from their tagged trees. A stable takes additions since the preceding published stable and a beta since the preceding publication. Keep every change file. Unpublished tags reserve versions but consume no notes. The UTC commit date makes reruns deterministic. The website uses the same reconstruction after publication in a separate changelog-only build. Static website publication remains a separate operation.

Recheck the tag and publication history after approval and before publishing. The same patch carries a digest of the prepared changelog, ordered published tags and their commit IDs, with the candidate included exactly once. Publication checks compare that digest against current refs and the file on disk without replaying Git history. Stage every asset on a draft. Publish stable as latest and beta as a prerelease. Only then refresh the fixed beta feed from that public asset. These are two GitHub operations, so an interrupted feed update needs a rerun. A rerun never replaces versioned public assets. A higher tag or release blocks a stale rerun.

An abandoned major tag can block every normal bump. Only an explicit `patch --after=vX.Y.Z` or `beta --after=vX.Y.Z-beta.N` can use a reservation on its own channel as the version base. It must be the highest reservation, unpublished and a strict ancestor of verified main. The notes baseline stays at the last applicable publication.

## Evidence and limits

`scripts/release/release.test.ts` exercises the command and preparation with invented Git history and a fake gh. A beta after a beta lists only the new fix. The stable lists both and preserves the historical section. The draft upload and live signing path require an owner-approved release. See [the runbook](../release.md).
