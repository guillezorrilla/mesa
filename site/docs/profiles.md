# Profiles and backups

Keep unrelated projects and notes separate by giving each profile its own vault. A profile groups configuration and work. It is not an operating system security boundary.

## Open another profile

Run `mesa profile list`. To create a separate environment, use `mesa profile create studio --new-vault` and `mesa profile open studio`. Complete setup there. Check `mesa profile` in the terminal before making more changes. An explicit `MESA_PROFILE` overrides the default.

## Move projects

Before [moving a project](/docs/cli#mesa-profile-move), inspect the source and destination vaults. Use `mesa profile moves` to find an interrupted move. Check the recorded state before choosing to finish or undo it.

## Back up and restore

Run `mesa backup create` to keep profile settings, registered projects and saved prompts. Mesa keeps the latest five. Back up repositories and vault files separately.

Restore portable data into a **new** profile with a new vault path. See [backup restore](/docs/cli#mesa-backup-restore). Check project paths and agent access in the restored profile before retiring the original.
