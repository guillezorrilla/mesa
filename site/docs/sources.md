# Connections and imports

Bring a ticket or a page into the project vault when it explains a decision the next session will need. Use [Tasks](/docs/tickets) for the live backlog.

## Connect a source

In **Settings > Connections**, pick the source and sign in. Check the workspace and permissions before granting access. Run `mesa sources list` to check connections. Browser sign-in through the Broker stores the token in Keychain.

## Import selected material

Choose the destination project. Start with one Jira issue, Confluence page or Notion page. Use [import](/docs/cli#import) for supported links and options. Inspect the raw snapshot and its note before importing a larger collection.

## Refresh and reuse

Run `mesa import list --project tide-api` to see what was fetched. Check the last snapshot before [refreshing](/docs/cli#mesa-import-refresh). A refresh can preserve a new version of the source. Use [import goal](/docs/cli#mesa-import-goal) to turn one item into a starting task.

Disconnecting a source affects future access. Review any material already copied into the [vault](/docs/vault) separately.
