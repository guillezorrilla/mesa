/** The lines of a machine in the person's SSH config. */
export const sshLines = (of: { alias: string; host: string; user: string; key: string }) =>
  `Host ${of.alias}
  HostName ${of.host}
  User ${of.user}
  IdentityFile ${of.key}
  IdentitiesOnly yes
  AddKeysToAgent yes
  UseKeychain yes
  ForwardAgent no
  ServerAliveInterval 5
  ServerAliveCountMax 3`;
